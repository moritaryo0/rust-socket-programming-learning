# Echoサーバー
シングルスレッドで受け付けた文字列をそのまま返すEchoサーバー

## 目的  
Tcpソケットの基本操作(bind,listen,read,write)を理解する

## 実装した内容
プログラムを起動しTcplistenerでポートを待ち受ける。  
書き込まれたバイト列をそのまま送り返す。  
シングルスレッドで1接続まで処理可能。

## 学習した内容
### bind & listen
```rust
let listener = TcpListener::bind("127.0.0.1:7000")?;
```
bindで指定したアドレスとポート(ここでは**127.0.0.1:7000**)を指定してlisten(接続待ち)状態にする。  
ポートの指定に失敗した場合はエラーが返される。  
#### 失敗例
- ポートが既に使用済み
    - 初期実装時(:8080)として使用済みでエラーが発生した。
- 無効なアドレス形式の場合
- 権限がない場合

ただしC言語でのソケットAPIでは
1. `socket()` ソケットを作る
2. `bind()` アドレス・ポートを紐づける
3. `listen()` 接続を待ち受ける

の段階で行うが、Rustにおいては`TcpListener::bind()`でこれらを一度に行っている。

### incoming()メソッドに関する内部処理

ここで、接続を待機する`incoming()`についてその中で起こっている処理についてclaudeに質問した内容の記録をまとめる。

```rust
    for stream in listener.incoming() {
        let mut stream = stream?;
        let mut buf = [0u8; 1024];

        loop {
            let n = stream.read(&mut buf)?;
            if n == 0 {
                break;
            }
            stream.write_all(&buf[..n])?;
        }
    }
```

### `incoming()`の処理の中身


標準ライブラリ内での`incoming()`で実装されている内容は自分自身への参照を持った構造体を返している。  
この構造体`Incoming`が実装しているトレイトの中身`Iterater`が`incoming()`の処理の中身である。

```rust
//Rust標準ライブラリ内で実装されているトレイト
impl<'a> Iterator for Incoming<'a> {
    type Item = io::Result<TcpStream>;

    fn next(&mut self) -> Option<io::Result<TcpStream>> {
        Some(self.listener.accept().map(|p| p.0))
    }
}
```
for文が処理される度トレイト内の`next()`が呼ばれる。  
`next()`メソッドの中にある`self.listener.accept()`は以下のようになっている  

```rust
pub fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
    let (a, addr) = self.0.accept()?;
    Ok((TcpStream(a), addr))
}
```
`self.0`は内部実装`(sys::net::TcpListener)`でOSごとに処理を実行し接続があるまで処理をブロッキングして待機。

```
for stream in listener.incoming()
        ↓
Incoming::next()
        ↓
TcpListener::accept()
        ↓
sys::net::TcpListener::accept() （OSごとの実装）
        ↓
OSのシステムコール (accept)
```
このように処理が下りて来て処理をブロックし接続まで待機する。  
ただし、`TcpListener::bind()`時点で**bind->listen**は完了しているのでここでは`bind()`で作られたキューにデータが入るのを待機する処理。  
```
接続が来たらaccept()を実行して接続処理を行い、成功すれば`OK(stream,addr)`を返す。  
        ↓
next()は.map()でOk(stream)に変換して返す。またはエラーを返す。
        ↓
incoming()がstreamに返ってきたaccept()の値を束縛してforループ開始
```
というような処理で待機から接続までが行われる。

### Read & Write ループ
```rust
let mut stream = stream?;
let mut buf = [0u8; 1024];
```
`stream?`でエラーを取り出す。`Ok()`が返っている場合は中身を取り出して`let mut stream`に束縛。  
`buf`はデータを受け取るためのバッファー

```rust
loop {
    let n = stream.read(&mut buf)?;
    if n == 0 {
        break;
    }
    stream.write_all(&buf[..n])?;
}
```
`loop`処理で相手からデータが送られてくる限り読み書きし続ける。  
`stream.read(&mut buf)`では`buf`に送られてきたデータを書き込むので所有権は渡さず書き込み権限を借用  
`if n == 0 { break; }`で`read()`が`0`を返した時切断とみなして`loop`を抜ける。  
`stream.write_all(&buf[..n])?;`は`read()`が読んだバイト数`(nバイト分)`を`buf`から切り出してその内容を相手に送り返す。  
ここで、`read()`は固定長の1024バイトすべてを読むわけではないので`n`を使い読んだバイト数を記録する。  
`read()`では`accept()`の時同様にデータが送られてくるまでブロッキングし、`loop`処理が止まる。  
通信が切断されれば`n = 0`を返し、データが送られて来たら処理が進む。

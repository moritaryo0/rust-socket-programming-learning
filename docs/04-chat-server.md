# 標準ライブラリを使用してチャットサーバーを構築
## 目的
複数クライアントが接続し送られてきたメッセージをブロードキャストで配信する実装を通じて、参加しているユーザーのリストを管理。処理の同期の扱い方を学ぶ。

## 実装した内容
今回はtokioやasync/awaitを用いた非同期サーバーは実装せず、標準のライブラリを使いクライアントのアドレスの管理とメッセージの配信だけを行う。  
そのため、今回は[02-multiclient-echo](./02-multiclient-echo-server.md)で実装した内容にブロードキャスト用の関数`broadcast()`を追加し、`handle_client()`を改変した。

## 学習した内容
### `type Clients = Arc<Mutex<Vec<Tcpstream>>>;`という型について
`type`は複雑な型を頻繁に使いまわす場合などに、型をモデル化することができる。
```rust
type Clients = Arc<Mutex<Vec<Tcpstream>>>;
```
とは、`Tcpstream`,`Vec`,`Mutex`,`Arc`の4つの型が入れ子構造になっている。それぞれの詳細をまとめると  
| 型 | 概要 | 実装内での役割 |  
|---|---|---|
|TcpStream|1接続の実体|通信そのもの|
|Vec|複数接続の集合|全クライアントを管理|  
|Mutex|1接続のみのアクセスを保証|複数スレッドからの同時書き換えを防ぐ|  
|Arc|所有権の共有|複数スレッドに同じデータを配る|

### `Mutex`について
`Mutex`は常に変数への書き込みが1つのスレッドのみから行われていることを保証する。
```rust
    for stream in listener.incoming() {
        let stream = stream?;
        let addr = stream.peer_addr()?;

        let count = Arc::clone(&count);
        count.fetch_add(1, Ordering::SeqCst);
        println!("{}が接続しました。現在の接続数は: {}", addr, count.load(Ordering::SeqCst));
        let stream_clone = stream.try_clone()?;
        clients.lock().unwrap().push(stream_clone); //.lock()後にpushする

        let clients = Arc::clone(&clients);
        thread::spawn(move || {
            handle_client(stream, addr, clients);
        });
    }
```
lock()されている間のほかのスレッドからの書き込みは解放されるまでキューに追加される。  
スコープから外れた時lock()は解除されるが、同一スレッド内で2回lock()してしまうとデッドロックに陥るので処理後に`drop()`を使い手動でムーブしてロックを開放する必要がある。

### シャドーイングについて
```rust
fn main () -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:7001")?;  
    let count = Arc::new(AtomicUsize::new(0));
    let clients: Clients = Arc::new(Mutex::new(Vec::new()));

    for stream in listener.incoming() {
        // ..中略
        let clients = Arc::clone(&clients);
        thread::spawn(move || {
            handle_client(stream, addr, clients);
        });
    }

    Ok(())
}
```
main関数内で`clients`は2度宣言されている。  
forループ内で新しく宣言された変数はそのループ内で使用されるが、最初の`clients`は新しい変数に借用しているだけなので次回以降のループでも変わらず使用できる。  
forループ内で宣言された`clients`は作成されたスレッドに所有権を`move`するのでその段階で所有権を失い、次のループに進む。  
参考情報: [【Rust】変数のスコープまとめ](https://zenn.dev/heppoko_quasar/articles/806fd48308e6c4)

`count`変数で使う`AtomicUsize`は操作が単純なインクリメントのみでロックの概念がない。
```rust
count.fetch_add(1, Ordering::SeqCst);
```
内部的にはCPUは1つの不可分な命令として実行することができるため、「読み込み→書き込み」が他のコアから割り込まれることなく完結できる。  
単純な操作にしか向かない代わりに簡潔な命令で済むので高速に動作する。  

## 補足
### 何故`clients`には`stream_clone`が必要で`addr`には必要ないか
`let addr = stream.peer_addr()?;`の`.peer_addr()`の戻り値の型は`SocketAddr`でソケットアドレスを取得する。  
本来Rust内では所有権をmoveしてしまうと元の変数は使えなくなるが、
```rust
fn handle_client(stream: TcpStream, addr: std::net::SocketAddr, clients: Clients) {
    let reader = BufReader::new(stream);

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };

        let msg = format!("{}: {}\n", addr, line);
        println!("メッセージを受信: {}", msg);
        broadcast(&clients, &msg, addr);
    }

    println!("{addr} が切断しました");
    // 切断したクライアントをリストから除去
    clients.lock().unwrap().retain(|c| {
        c.peer_addr().map(|a| a != addr).unwrap_or(false)
    });
}
```
のように`addr`はそのまま値渡しが可能。  
`SocketAddr`型はアドレスの値が代入された列挙型で、Copyトレイトが実装されている。  
Copyトレイトを実装した型は、代入・関数渡しのときにmoveではなくビットコピーが行われるのでそのまま値を渡すことができる。  
`SocketAddr`も`&SocketAddr`のようにして借用することはできるが、内部的には今回のコードで行う理由はあまり意味はない（ヒープ領域を持たないため）。
一方で以下のようなヒープ領域を確保する型の場合はそのままビット単位でコピーしてしまうと同じヒープ領域を指す値が2つできてしまうので、`Clone`のように明示的に複製する必要がある。

**Copyにできない（=所有権を意識する必要がある）型の例**
- String（ヒープ上の文字列データを所有）
- Vec<T>（ヒープ上の配列を所有）
- TcpStream（OSのソケットという実体を所有）
- Box<T>, Arc<T>, Mutex<T>（何かを所有・管理する型）
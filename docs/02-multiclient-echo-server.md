# Echoサーバーのマルチクライアント対応(スレッドで並行処理)  
## 目的  
[01-echo-server.md](./01-echo-server.md)で作ったEchoサーバーにスレッドを使ったマルチクライアント化を実装し、その内容を理解することでRustにおけるスレッドの使い方と所有権に関する仕様の復習をする。  

## 実装した内容
[01-echo-server.md](./01-echo-server.md)で実装した`incoming()`以降のforループの中身を`handle_client()`を作成して切り出した。  
`incoming()`は接続を待つことに専念するように。  
`Arc<AtomicUsize>`でスレッドをまたいでも変数を共有できるようにし、接続、切断時にLogと接続数を確認できるようにした。  

## 学習した内容
### `thread::spawn()`でスレッドを作る

```rust
//更新した実装
fn handle_client(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 1024];
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 { return Ok(()) ; }
        let msg = String::from_utf8_lossy(&buf[..n]);
        println!("受信しました: {}", msg);

        stream.write_all(&buf[..n])?;
    }
}

for stream in listener.incoming() {
    let stream = stream?;
    let count = Arc::clone(&count);
    count.fetch_add(1, Ordering::SeqCst);
    println!("接続しました。現在の接続数は: {}", count.load(Ordering::SeqCst));
    thread::spawn(move || {
        if let Err(e) = handle_client(stream) {
            eprint!("接続エラー: {}", e);
        }
        count.fetch_sub(1, Ordering::SeqCst);
        println!("切断しました。接続数は:{}", count.load(Ordering::SeqCst));
    });
}
```
ライブラリでの`spawn()`内の実装は以下
```rust
pub fn spawn<F, T>(f: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
```
`F`はスレッドが分岐して実行されるクロージャー(`FnOnce()`は所有権を消費してhandle_client()を実行してループ)  
`T`は最終的に`F`の戻り値。今回のEchoサーバーでは特にない。  

```rust
//処理のフロー
thread::spawn(closure)が呼ばれる
        ↓
OSに命令が飛びスレッドが作成される
        ↓
JoinHandleを受け取り[main]は次のループで接続待機
        ↓
closure.call_once()が呼ばれhandle_client()を実行する
        ↓
Echoサーバーで切断まで無限ループ
```

>[!IMPORTANT]
>この時` thread::spawn(move || if let Err(e) = handle_client(stream) ~~); `の`move`の部分について、`move || if let Err(e) = handle_client(stream) ~~`は`spawn()`の引数になるクロージャーで、`stream`、`count`の所有権は新たに作られたスレッドのクロージャー、つまり  
>```rust
> F: FnOnce() -> T + Send + 'static,  //handle_client()を一度だけ実行して消える
>```  
>に引き継がれる。つまりこの2変数は所有権を移したのでこれ以降`main`内では使うことができない。  
>そのあと次のforループで新しい変数が用意される。(`count`の型`Arc<AtomicUsize>`は後に記述する)

----

### 接続数`count`のスレッドを跨いだ共有
サーバーに接続があったとき、切断されたとき、メッセージを受信したときにそれぞれログを出したいと思ったので、実装した。  
問題はRustは`stream`のように所有権を渡してしまうとクロージャーや引数が所有権を持ってmainの所有権は無くなるので増減できない。  
なので`AtomicUsize`とスマートポインタ`Arc`を使用する  


### `Arc`と`AtomicUsize`とは  
参考情報 :[Arcの仕組みを理解する](https://zenn.dev/fast/articles/989065f459b99b)  
`Arc`はRustでスレッド間の変数の共有を安全に行うためのスマートポインタ  
```rust
pub struct Arc<T: ?Sized, A: Allocator = Global> {
    ptr: NonNull<ArcInner<T>>,
    phantom: PhantomData<ArcInner<T>>,
    alloc: A,
}

#[repr(C)]
struct ArcInner<T: ?Sized> {
    strong: Atomic<usize>,  // AtomicUsizeと同等（nightlyのgeneric_atomic機能）
    weak: Atomic<usize>,
    data: T, //データそのもの
}
```
`Arc`の実装は上のようになっており、その中身は構造体`ArcInnner<T>`に格納されたデータの場所を示すポインタ。  
`ArcInner`はデータ本体と作成された`Arc`の数と`Weak`の数を管理する。

`Arc:new()`で参照カウンタとヒープを確保し、ポインタを`Arc`が保持。  
`Arc::clone()`ではデータのコピーをするのではなく、`ArcInner`を示すポインタをコピーした`Arc`を新たに作成する。  
この時`Arc`の数は`strong`で管理され、疑似的に複数の`Arc`に`ArcInner`は所有され、データそのものは`data: T`に格納され、`ArcInner`が所有。  
クロージャーが終了したりして所有権を失うと参照カウンタが減少する。カウントがデクリメントされていき、0になるとデータが解放される。  

```rust
fn main () -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:7001")?;  
    let count = Arc::new(AtomicUsize::new(0));

    for stream in listener.incoming() {
        let stream = stream?;
        let count = Arc::clone(&count);
        count.fetch_add(1, Ordering::SeqCst);
        println!("接続しました。現在の接続数は: {}", count.load(Ordering::SeqCst));
        thread::spawn(move || {
            if let Err(e) = handle_client(stream) {
                eprint!("接続エラー: {}", e);
            }
            count.fetch_sub(1, Ordering::SeqCst);
            println!("切断しました。接続数は:{}", count.load(Ordering::SeqCst));
        });
    }

    Ok(())
}
```

今回の実装では`count`を`Arc::new()`で作成し、forループ内で`Arc::clone()`で作成。  
`Arc::new()`はmainが動き続ける間dropされていないので`Arc<AtomicUsize>`はループ中残り続ける。  
接続、切断が来たらカウントを増減後`println!()`
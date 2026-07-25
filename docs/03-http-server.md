# 簡易的なHTTPサーバーの構築
## 目的
HTTPリクエスト、レスポンスの構文を理解し、解析と内容ごとの処理を自ら実装することでWebサーバーの基礎を把握する。

## 実装した内容
前回までに構築してきたTCP接続を利用して、ソケット通信の部分を改変してHTTP通信を行うようにした。
送られてきたリクエストを切り分けて、メソッドとパスを確認して簡易的なルーティングとレスポンスを構築した。  
htmlファイルを設置してルーティングすることで、ブラウザからアドレスにアクセスしてページにアクセス可能にした。

## 学習した内容
### HTTP通信のリクエストとレスポンスのフォーマット  
HTTPリクエストは以下のように行ごとに役割を持つ。
|行数|リクエスト|レスポンス|
|---|---|---|
|1行目|`GET / HTTP/1.1\r\n`|`HTTP/1.1 200 OK\r\n`|
|2行目|`Host: 127.0.0.1:7001\r\n`|`Content-Type: text/html\r\n`|
|3行目|`User-Agent: curl/8.0\r\n`|`Content-Length: 13\r\n`|
|4行目|`\r\n`|`\r\n`|
|5行目|`本文(POSTなどの場合)`|`htmlファイルの中身やテキストなど`|

1行目はリクエストの場合は`メソッド、パス、バージョン`、レスポンスでは`バージョン、ステータス、説明`の順。2行目以降はヘッダーで空行を挟んで本文という構成。  

具体的な実装に関してはこのようになっている。
```rust
//改変したhandle_client()の中身
fn handle_client(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 1024];    
    let n = stream.read(&mut buf)?;
    let request = String::from_utf8_lossy(&buf[..n]); //1.リクエストを受信
    println!("受信しました: {}", request);
    
    let request_line = request.lines().next().unwrap_or("");　//2.一行目を切り出す。
    let mut parts = request_line.split_whitespace(); //3.空白ごとに分割してリスト化
    let method = parts.next().unwrap_or(""); //4."GET"を取り出す
    let path = parts.next().unwrap_or(""); //5.パス "/"などを取り出す
    
    let (status, content_type, body) = if method != "GET" { //methodの確認
        ("405 Method Not Allowed", "text/plain", "Method Not Allowed".to_string())
    } else {
        match path { //pathごとに簡易的にルーティング
            "/" => ("200 OK", "text/html", fs::read_to_string("./html/index.html").unwrap()),
            "/about" => ("200 OK", "text/html", fs::read_to_string("./html/about.html").unwrap()),
            _ => ("404 NOT FOUND", "text/plain", "Not Found".to_string()),
        }
    };

    let responce = format!( //responceを構築して返信。
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\r\n{}",
        status,
        content_type,
        body.len(),
        body
    );

    stream.write_all(responce.as_bytes())?; //as_bytes()で文字列をバイト列にして送信
    Ok(())
}
```
実際にステータス、ルーティング、メソッドの処理についてブラウザで確認した。  
`127.0.0.1:7001` (Hello World)
![alt text](./image/スクリーンショット%202026-07-25%20153959.png)

`127.0.0.1:7001/about` (About Page)
![alt text](./image/スクリーンショット%202026-07-25%20154014.png)

`127.0.0.1:7001/test` (Not Found)
![alt text](./image/スクリーンショット%202026-07-25%20154039.png)

ターミナル上でのアクセス
```bash
morita:~/rust-practice$ nc 127.0.0.1 7001
~適当な入力~
HTTP/1.1 405 Method Not Allowed
Content-Type: text/plain
Content-Length: 18

Method Not Allowed
```

サーバーのlog
```bash
受信しました: GET /.well-known/appspecific/com.chrome.devtools.json HTTP/1.1
Host: 127.0.0.1:7001
Connection: keep-alive
Sec-Fetch-Site: same-origin
Sec-Fetch-Mode: no-cors
Sec-Fetch-Dest: empty
User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Safari/537.36
Accept-Encoding: gzip, deflate, br, zstd
Accept-Language: ja-JP,ja;q=0.9,en-US;q=0.8,en;q=0.7


切断しました。接続数は:0
```

### `match`の分岐で躓いた点
最初にルーティングでhtmlファイルを読めるようにしようとして以下のように実装した。
```rust
match path {
    "/" => ("200 OK", "text/plain", "./html/index.html"),
    "/about" => ("200 OK", "text/plain", "./html/about.html"),
    _ => ("404 NOT FOUND", "text/plain", "Not Found"),
}
```
しかしこれでは文字列`"./html/index.html"`が返ってきた。  
原因は`content-type`ヘッダーが`text/plain`になっている点と、本文がファイルではなく文字列そのものである点。  
それらを改善するために以下のようにするとコンパイルエラーが起きた。
```rust
match path {
    "/" => ("200 OK", "text/html", fs::read_to_string("./html/index.html").unwrap()),
    "/about" => ("200 OK", "text/html", fs::read_to_string("./html/about.html").unwrap()),
    _ => ("404 NOT FOUND", "text/plain", "Not Found"),
}
//今回は練習用なのでエラー処理は仮に.unwrap()としている。
```
こうすれば指定したファイルの中身を`String型`で読み取って返せるはずであったが、コンパイルエラーの原因は`"Not Found"`の型が`&str`であったためにエラーが起きた。  
`match`では返す型はアームごとに統一する必要がある。  
そのため最終的に以下のような実装になった。  
```rust
let (status, content_type, body) = if method != "GET" {
    ("405 Method Not Allowed", "text/plain", "Method Not Allowed".to_string())
} else {
    match path { 
        "/" => ("200 OK", "text/html", fs::read_to_string("./html/index.html").unwrap()),
        "/about" => ("200 OK", "text/html", fs::read_to_string("./html/about.html").unwrap()),
        _ => ("404 NOT FOUND", "text/plain", "Not Found".to_string()),
    }
};
```
こうすると型が`String`で統一されて動作した。
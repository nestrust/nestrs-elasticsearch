use elasticsearch_nest::template_profile::{
    Elasticsearch8Error, Elasticsearch8Options, Elasticsearch8Profile,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

struct Fixture {
    addr: std::net::SocketAddr,
    state: Arc<State>,
    listener: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct State {
    stopped: AtomicBool,
    exists: AtomicBool,
    captured: Mutex<Vec<Value>>,
}

impl Fixture {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let state = Arc::new(State::default());
        let task_state = state.clone();
        let task = thread::spawn(move || {
            while !task_state.stopped.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((socket, _)) => {
                        let handler_state = task_state.clone();
                        thread::spawn(move || serve(socket, &handler_state));
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(4))
                    }
                    Err(error) => panic!("loopback listener failed: {error}"),
                }
            }
        });
        Self {
            addr,
            state,
            listener: Some(task),
        }
    }

    fn url(&self) -> String {
        format!("http://{}", self.addr)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.state.stopped.store(true, Ordering::Release);
        self.listener.take().unwrap().join().unwrap();
    }
}

fn serve(mut stream: TcpStream, state: &State) {
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(&mut stream);
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap() == 0 {
        return;
    }
    let mut request_line = line.split_whitespace();
    let method = request_line.next().unwrap().to_owned();
    let target = request_line.next().unwrap().to_owned();
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).unwrap();
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    let mut headers = HashMap::new();
    loop {
        line.clear();
        reader.read_line(&mut line).unwrap();
        if line.trim().is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap();
        headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
    }
    let mut body = vec![
        0;
        headers
            .get("content-length")
            .map(|n| n.parse().unwrap())
            .unwrap_or(0)
    ];
    reader.read_exact(&mut body).unwrap();
    let body = String::from_utf8(body).unwrap();
    let path = url.path();
    let authorization = headers
        .get("authorization")
        .map(|v| v.split_once(' ').unwrap().0);
    if authorization == Some("ApiKey") {
        assert_eq!(
            headers["authorization"],
            "ApiKey c3ludGhldGljLWtleTpzeW50aGV0aWMtc2VjcmV0"
        );
    } else if authorization == Some("Basic") {
        assert_eq!(
            headers["authorization"],
            "Basic c3ludGhldGljLWJhc2ljLXVzZXI6c3ludGhldGljLWJhc2ljLXBhc3N3b3Jk"
        );
    }
    let product = path != "/no-product/_count";
    state.captured.lock().unwrap().push(normalize(json!({
        "method":method, "path":path, "query":query, "body":body,
        "accept":headers.get("accept"), "contentType":headers.get("content-type"),
        "authorization":authorization, "responseProduct":product,
    })));
    let (status, response) = match (method.as_str(), path) {
        ("HEAD", "/fixture-products") => (
            if state.exists.load(Ordering::Relaxed) {
                "200 OK"
            } else {
                "404 Not Found"
            },
            None,
        ),
        ("PUT", "/fixture-products") => {
            state.exists.store(true, Ordering::Relaxed);
            ("200 OK", Some(json!({"acknowledged":true})))
        }
        ("GET", "/fixture-products/_count" | "/no-product/_count") => {
            ("200 OK", Some(json!({"count":2})))
        }
        ("GET", "/timeout-fixture/_count") => {
            thread::sleep(Duration::from_millis(300));
            ("200 OK", Some(json!({"count":0})))
        }
        ("POST", "/fixture-products/_search") => (
            "200 OK",
            Some(json!({"hits":{"hits":[{"_source":{"name":"Tiếng Việt"}}]}})),
        ),
        ("POST", "/_bulk") => (
            "200 OK",
            Some(json!({"errors":true, "items":[
                {"index":{"_id":"one", "status":201}},
                {"index":{"_id":"two", "status":400, "error":{"type":"mapper_parsing_exception","reason":"synthetic item error"}}}
            ]})),
        ),
        ("DELETE", "/fixture-products/_doc/missing") => {
            ("404 Not Found", Some(json!({"result":"not_found"})))
        }
        ("DELETE", "/fixture-products/_doc/other-error") => {
            ("400 Bad Request", Some(json!({"error":"synthetic error"})))
        }
        _ => panic!("unexpected local fixture request {method} {path}"),
    };
    let body = response.map(|value| value.to_string()).unwrap_or_default();
    let product_header = if product {
        "x-elastic-product: Elasticsearch\r\n"
    } else {
        ""
    };
    // The deliberately timed-out client may already have closed this fixture connection.
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{product_header}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn normalize(mut captured: Value) -> Value {
    let raw = captured["body"].as_str().unwrap();
    if !raw.is_empty() {
        captured["body"] = if captured["path"] == "/_bulk" {
            assert!(
                raw.ends_with('\n'),
                "bulk request must be newline-terminated"
            );
            Value::Array(
                raw.lines()
                    .map(|line| serde_json::from_str(line).unwrap())
                    .collect(),
            )
        } else {
            serde_json::from_str(raw).unwrap()
        };
    }
    captured
}

#[tokio::test]
async fn rust_profile_matches_pinned_official_node_http_capture() {
    let fixture = Fixture::new();
    let url = fixture.url();
    let keyed = Elasticsearch8Profile::new(
        Elasticsearch8Options::new(&url)
            .basic_auth("synthetic-basic-user", "synthetic-basic-password")
            .api_key("c3ludGhldGljLWtleTpzeW50aGV0aWMtc2VjcmV0"),
    )
    .unwrap();
    assert_eq!(keyed.request_timeout(), Duration::from_millis(5000));
    assert!(!keyed.index_exists("fixture-products").await.unwrap());
    let mappings = json!({"properties":{"name":{"type":"text"}}});
    let settings = json!({"analysis":{"analyzer":{"fixture":{"type":"custom","tokenizer":"standard","filter":["lowercase"]}}}});
    assert_eq!(
        keyed
            .create_index("fixture-products", &mappings, &settings)
            .await
            .unwrap()["acknowledged"],
        true
    );
    assert!(keyed.index_exists("fixture-products").await.unwrap());
    assert_eq!(keyed.count("fixture-products").await.unwrap(), 2);
    let search = json!({"query":{"match":{"name":"Việt"}},"size":3,"sort":[{"name":"asc"}],"track_total_hits":true});
    assert_eq!(
        keyed.search("fixture-products", &search).await.unwrap()["hits"]["hits"][0]["_source"]["name"],
        "Tiếng Việt"
    );
    let batch = [
        ("one", json!({"id":"one","name":"Tiếng Việt"})),
        ("two", json!({"id":"two","name":"fixture"})),
    ];
    assert!(
        !keyed
            .bulk_index::<Value>("fixture-products", &[])
            .await
            .unwrap()
            .errors
    );
    let bulk = keyed.bulk_index("fixture-products", &batch).await.unwrap();
    assert!(bulk.errors);
    assert_eq!(bulk.items[0].index.status, 201);
    assert_eq!(bulk.items[1].index.id.as_deref(), Some("two"));
    assert_eq!(
        bulk.items[1].index.error.as_ref().unwrap().kind,
        "mapper_parsing_exception"
    );
    assert!(
        !keyed
            .delete_if_present("fixture-products", "missing")
            .await
            .unwrap()
    );
    assert!(
        matches!(keyed.delete_if_present("fixture-products", "other-error").await, Err(Elasticsearch8Error::Status(status)) if status == 400)
    );
    let basic = Elasticsearch8Profile::new(
        Elasticsearch8Options::new(&url)
            .basic_auth("synthetic-basic-user", "synthetic-basic-password"),
    )
    .unwrap();
    assert_eq!(basic.count("fixture-products").await.unwrap(), 2);
    let anonymous = Elasticsearch8Profile::new(
        Elasticsearch8Options::new(&url).basic_auth("incomplete-basic-user", ""),
    )
    .unwrap();
    assert_eq!(anonymous.count("fixture-products").await.unwrap(), 2);
    let limited = Elasticsearch8Profile::new(
        Elasticsearch8Options::new(&url).request_timeout(Duration::from_millis(100)),
    )
    .unwrap();
    assert!(
        matches!(limited.count("timeout-fixture").await, Err(Elasticsearch8Error::Request(error)) if error.is_timeout())
    );
    assert!(matches!(
        anonymous.count("no-product").await,
        Err(Elasticsearch8Error::ProductNotSupported)
    ));

    let capture: Value =
        serde_json::from_str(include_str!("fixtures/node-8.19.1-wire.json")).unwrap();
    let expected: Vec<_> = capture["requests"]
        .as_array()
        .unwrap()
        .iter()
        .cloned()
        .map(normalize)
        .collect();
    assert_eq!(*fixture.state.captured.lock().unwrap(), expected);
}

#[test]
fn profile_rejects_embedded_credentials_and_invalid_timeout() {
    assert!(matches!(
        Elasticsearch8Profile::new(Elasticsearch8Options::new(
            "https://synthetic:secret@127.0.0.1"
        )),
        Err(Elasticsearch8Error::InvalidNode)
    ));
    assert!(matches!(
        Elasticsearch8Profile::new(
            Elasticsearch8Options::new("https://127.0.0.1").request_timeout(Duration::ZERO)
        ),
        Err(Elasticsearch8Error::InvalidTimeout)
    ));
}

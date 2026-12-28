use std::io::BufReader;
use std::process::{Command, Stdio};

use lsp_server::{Message, Notification, Request};
use serde_json::{Value, json};

const URI: &str = "file:///test.mini";

fn request(id: i32, method: &str, params: Value) -> Message {
    Request::new(id.into(), method.to_string(), params).into()
}

fn notify(method: &str, params: Value) -> Message {
    Notification::new(method.to_string(), params).into()
}

// Send the full conversation, including exit, before reading results. A missing
// reply then fails an assertion instead of blocking the test waiting for it.
fn run(messages: Vec<Message>) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mini-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for msg in [
        request(0, "initialize", json!({"capabilities":{}})),
        notify("initialized", json!({})),
    ]
    .into_iter()
    .chain(messages)
    .chain([
        request(100, "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]) {
        msg.write(&mut stdin).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let mut reader = BufReader::new(output.stdout.as_slice());
    let mut replies = vec![];
    while let Some(msg) = Message::read(&mut reader).unwrap() {
        replies.push(serde_json::to_value(msg).unwrap());
    }
    assert_eq!(
        replies.remove(0)["result"]["capabilities"]["positionEncoding"],
        "utf-16"
    );
    assert_eq!(replies.pop().unwrap()["id"], 100);
    replies
}

fn open(text: &str) -> Message {
    notify(
        "textDocument/didOpen",
        json!({"textDocument":{"uri":URI,"version":1,"languageId":"mini","text":text}}),
    )
}

#[test]
fn shadowed_variables_have_distinct_references_and_rename_edits() {
    let pos = json!({"textDocument":{"uri":URI},"position":{"line":1,"character":8}});
    let mut refs = pos.clone();
    refs["context"] = json!({"includeDeclaration":false});
    let rename = |id, name: &str| {
        let mut p = pos.clone();
        p["newName"] = json!(name);
        request(id, "textDocument/rename", p)
    };
    let replies = run(vec![
        open("let 值 = 1;\nlet 值 = 值 + 1;\nprint(值);\nlet other = input();"),
        request(1, "textDocument/definition", pos.clone()),
        request(2, "textDocument/references", refs),
        request(3, "textDocument/hover", pos.clone()),
        request(4, "textDocument/completion", pos.clone()),
        request(5, "textDocument/prepareRename", pos.clone()),
        rename(6, "旧值"),
        rename(7, "let"),
        rename(8, "other"),
        rename(9, "x = 1; let y"),
    ]);
    assert_eq!(replies[0]["params"]["diagnostics"], json!([]));
    assert_eq!(
        replies[1]["result"]["range"]["start"],
        json!({"line":0,"character":4})
    );
    assert_eq!(replies[2]["result"].as_array().unwrap().len(), 1);
    assert!(
        replies[3]["result"]["contents"]
            .as_str()
            .unwrap()
            .contains("值: i64")
    );
    let items = replies[4]["result"].as_array().unwrap();
    assert!(items.iter().any(|i| i["label"] == "值"));
    assert!(!items.iter().any(|i| i["label"] == "other"));
    assert_eq!(replies[5]["result"]["start"]["character"], 8);
    let edits = replies[6]["result"]["changes"][URI].as_array().unwrap();
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[1]["range"], replies[5]["result"]);
    assert_eq!(edits[1]["newText"], "旧值");
    for response in &replies[7..] {
        assert!(response["error"].is_object());
    }
}

#[test]
fn edits_use_utf16_and_clear_diagnostics() {
    let doc = json!({"uri":URI});
    let replies = run(vec![
        open("/*😀*/print(x);\r\n"),
        notify(
            "textDocument/didChange",
            json!({"textDocument":{"uri":URI,"version":2},"contentChanges":[
                {"range":{"start":{"line":0,"character":12},"end":{"line":0,"character":13}},"text":"值"},
                {"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},"text":"let 值 = 2;\r\n"}
            ]}),
        ),
        notify(
            "textDocument/didChange",
            json!({"textDocument":{"uri":URI,"version":1},"contentChanges":[{"text":"bad"}]}),
        ),
        request(
            1,
            "textDocument/definition",
            json!({"textDocument":doc,"position":{"line":1,"character":12}}),
        ),
        notify(
            "textDocument/didChange",
            json!({"textDocument":{"uri":URI,"version":3},"contentChanges":[{"text":"print(y);"}]}),
        ),
        notify("textDocument/didClose", json!({"textDocument":doc})),
    ]);
    assert_eq!(replies.len(), 5);
    let error = &replies[0]["params"]["diagnostics"][0];
    assert_eq!(error["code"], "UndefinedVariable");
    assert_eq!(error["range"]["start"]["character"], 12);
    assert_eq!(replies[1]["params"]["diagnostics"], json!([]));
    assert_eq!(
        replies[2]["result"]["range"]["start"],
        json!({"line":0,"character":4})
    );
    assert_eq!(replies[3]["params"]["version"], 3);
    assert_eq!(replies[4]["params"]["diagnostics"], json!([]));
}

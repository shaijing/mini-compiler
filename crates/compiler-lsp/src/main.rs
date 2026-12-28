//! Single-threaded stdio language server. Process edits and requests in wire order.
mod document;
mod features;

use std::collections::HashMap;
use std::error::Error;

use document::Document;
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    TextDocumentPositionParams,
};
use serde_json::{Value, json};

type Documents = HashMap<String, Document>;

fn main() -> Result<(), Box<dyn Error>> {
    let (connection, threads) = Connection::stdio();
    connection.initialize(json!({
        "positionEncoding": "utf-16",
        "textDocumentSync": {"openClose":true,"change":2},
        "completionProvider": {},
        "hoverProvider": true,
        "definitionProvider": true,
        "referencesProvider": true,
        "renameProvider": {"prepareProvider":true}
    }))?;
    let mut docs = Documents::new();
    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request)? {
                    break;
                }
                connection.sender.send(respond(&docs, request).into())?;
            }
            Message::Notification(note) => match update(&mut docs, note) {
                Ok(Some(notification)) => connection.sender.send(notification.into())?,
                Ok(None) => {}
                Err(error) => eprintln!("Invalid notification: {error}"),
            },
            Message::Response(_) => {}
        }
    }
    drop(connection);
    threads.join()?;
    Ok(())
}

fn update(docs: &mut Documents, note: Notification) -> serde_json::Result<Option<Notification>> {
    let uri = match note.method.as_str() {
        "textDocument/didOpen" => {
            let p: DidOpenTextDocumentParams = serde_json::from_value(note.params)?;
            let d = p.text_document;
            docs.insert(d.uri.as_str().to_owned(), Document::new(d.text, d.version));
            d.uri
        }
        "textDocument/didChange" => {
            let p: DidChangeTextDocumentParams = serde_json::from_value(note.params)?;
            let d = p.text_document;
            if docs
                .get_mut(d.uri.as_str())
                .and_then(|doc| doc.change(d.version, p.content_changes))
                .is_none()
            {
                return Ok(None);
            }
            d.uri
        }
        "textDocument/didClose" => {
            let p: DidCloseTextDocumentParams = serde_json::from_value(note.params)?;
            docs.remove(p.text_document.uri.as_str());
            p.text_document.uri
        }
        _ => return Ok(None),
    };
    let mut params = json!({"uri":uri,"diagnostics":[]});
    if let Some(doc) = docs.get(uri.as_str()) {
        params["version"] = json!(doc.version);
        params["diagnostics"] = Value::Array(
            doc.analysis
                .diagnostics
                .iter()
                .map(|d| {
                    json!({
                        "source":"mini","severity":1,"code":format!("{:?}",d.kind),
                        "message":d.message,"range":doc.range(d.span)
                    })
                })
                .collect(),
        );
    }
    Ok(Some(Notification::new(
        "textDocument/publishDiagnostics".into(),
        params,
    )))
}

fn respond(docs: &Documents, request: Request) -> Response {
    let Request { id, method, params } = request;
    if !matches!(
        method.as_str(),
        "textDocument/completion"
            | "textDocument/hover"
            | "textDocument/definition"
            | "textDocument/references"
            | "textDocument/prepareRename"
            | "textDocument/rename"
    ) {
        return Response::new_err(id, ErrorCode::MethodNotFound as i32, method);
    }
    match query(docs, &method, params) {
        Ok(result) => Response::new_ok(id, result),
        Err(message) => Response::new_err(id, ErrorCode::InvalidParams as i32, message),
    }
}

fn query(docs: &Documents, method: &str, params: Value) -> Result<Value, String> {
    let p: TextDocumentPositionParams =
        serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
    let uri = &p.text_document.uri;
    let doc = docs.get(uri.as_str()).ok_or("Document not open")?;
    let byte = doc.offset(p.position).ok_or("Invalid UTF-16 position")?;
    if method == "textDocument/completion" {
        return Ok(doc.completions(byte));
    }
    if method == "textDocument/hover" {
        return Ok(doc.hover(byte));
    }
    let Some((usage, def)) = doc.symbol(byte) else {
        return Ok(Value::Null);
    };
    Ok(match method {
        "textDocument/definition" => json!(doc.location(uri, def)),
        "textDocument/references" => {
            let include = params["context"]["includeDeclaration"]
                .as_bool()
                .ok_or("Missing includeDeclaration")?;
            json!(
                doc.occurrences(def, include)
                    .map(|s| doc.location(uri, s))
                    .collect::<Vec<_>>()
            )
        }
        "textDocument/prepareRename" if doc.analysis.diagnostics.is_empty() => {
            json!(doc.range(usage))
        }
        "textDocument/rename" => doc.rename(
            uri,
            def,
            params["newName"].as_str().ok_or("Missing newName")?,
        )?,
        _ => Value::Null,
    })
}

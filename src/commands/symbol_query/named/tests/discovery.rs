use super::{
    Fixture, LspPeer, SymbolDiscovery, SymbolKind, SymbolMatch, path_to_file_uri,
    select_named_anchors, serve_index, serve_symbols, utf16_position,
};
use serde_json::json;
use std::time::Duration;

impl Fixture {
    fn discover(
        &self,
        discovery: SymbolDiscovery,
        serve: impl FnOnce(&mut LspPeer) + Send + 'static,
    ) -> crate::error::Result<Vec<SymbolMatch>> {
        let (mut client, server) =
            LspPeer::spawn_lua(&self.dir, Duration::from_secs(5), move |peer| {
                serve(peer);
                peer.finish();
            });
        let result = select_named_anchors(
            &self.workspace,
            &self.initialize,
            &mut client,
            &self.config,
            self.request(false),
            discovery,
        );
        client.shutdown()?;
        server
            .join()
            .map_err(|_| crate::error::Error::unexpected("unexpected discovery requests"))?;
        result
    }

    fn with_providers(workspace: bool, document: bool) -> Self {
        let mut fixture = Self::new(20);
        fixture.initialize =
            crate::lsp::InitializeResponse::from_raw_value(json!({"capabilities":{
                "workspaceSymbolProvider":workspace, "documentSymbolProvider":document,
            }}))
            .expect("discovery capabilities");
        fixture
    }
}

#[test]
fn indexed_lookup_starts_with_workspace_query_and_open_all_uses_it_only_as_fallback() {
    for mode in [SymbolDiscovery::Workspace, SymbolDiscovery::OpenAll] {
        let fixture = Fixture::new(20);
        if mode == SymbolDiscovery::Workspace {
            for index in 3..1000 {
                fixture
                    .dir
                    .write_file(&format!("{index}.lua"), "local target = 1");
            }
        }
        let anchor = SymbolMatch {
            name: Some("target".into()),
            kind: Some(SymbolKind::FUNCTION),
            path: fixture.dir.path().join("a.lua"),
            position: utf16_position(0, 32),
            line_content: "local note = 'привет 😀'; local target = 1".into(),
            full_content: None,
        };
        let uri = path_to_file_uri(&anchor.path).expect("uri");
        let matches = fixture
            .discover(mode, move |peer| {
                if mode == SymbolDiscovery::OpenAll {
                    serve_symbols(peer, 20, false);
                }
                serve_index(peer, &uri);
            })
            .expect("workspace matches");
        assert_eq!(matches, vec![anchor]);
    }
}

#[test]
fn document_only_servers_need_no_workspace_fallback() {
    for matching in [true, false] {
        let fixture = Fixture::with_providers(false, true);
        let matches = fixture
            .discover(SymbolDiscovery::OpenAll, move |peer| {
                serve_symbols(peer, 20, matching);
            })
            .expect("document matches");
        assert_eq!(matches.len(), if matching { 3 } else { 0 });
    }
}

#[test]
fn unavailable_discovery_fails_before_sending_requests() {
    for (mode, expected) in [
        (SymbolDiscovery::Workspace, "--open-all"),
        (SymbolDiscovery::OpenAll, "documentSymbol"),
    ] {
        let fixture = Fixture::with_providers(
            mode == SymbolDiscovery::OpenAll,
            mode == SymbolDiscovery::Workspace,
        );
        let error = fixture
            .discover(mode, |_| {})
            .expect_err("missing provider");
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn empty_index_primes_only_one_document_and_never_switches_to_open_all() {
    let matches = Fixture::new(20)
        .discover(SymbolDiscovery::Workspace, |peer| {
            for attempt in 0..=5 {
                if attempt == 1 {
                    let open = peer.read();
                    assert_eq!(open["method"], "textDocument/didOpen");
                    let request = peer.read();
                    assert_eq!(request["method"], "textDocument/documentSymbol");
                    peer.reply(&request, json!([]));
                }
                let request = peer.read();
                assert_eq!(request["method"], "workspace/symbol");
                peer.reply(&request, json!([]));
            }
        })
        .expect("empty index");
    assert_eq!(matches, Vec::new());
}

fn reject_workspace_request(peer: &mut LspPeer, message: &str) {
    let request = peer.read();
    assert_eq!(request["method"], "workspace/symbol");
    peer.send(&json!({"jsonrpc":"2.0", "id":request["id"],
        "error":{"code":-32603,"message":message}}));
}

#[test]
fn startup_error_primes_one_file_before_retrying() {
    let fixture = Fixture::new(20);
    let uri = path_to_file_uri(&fixture.dir.path().join("a.lua")).expect("uri");
    let matches = fixture
        .discover(SymbolDiscovery::Workspace, move |peer| {
            reject_workspace_request(peer, "No Project");
            let request = peer.document_request();
            peer.reply(&request, json!([]));
            serve_index(peer, &uri);
        })
        .expect("retry");
    assert_eq!(matches.len(), 1);
}

#[test]
fn permanent_search_errors_do_not_start_document_discovery() {
    let error = Fixture::new(20)
        .discover(SymbolDiscovery::Workspace, |peer| {
            reject_workspace_request(peer, "query rejected");
        })
        .expect_err("query failure");
    assert!(error.contains("query rejected"));
}

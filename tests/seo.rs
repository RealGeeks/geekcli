//! `geekcli seo …` against a mock site.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use assert_cmd::Command;
use mockito::{Matcher, Server, ServerGuard};
use predicates::prelude::*;
use serde_json::Value;

fn cmd(server: &ServerGuard, dir: &tempfile::TempDir) -> Command {
    let mut c = Command::cargo_bin("geekcli").unwrap();
    c.env_clear()
        .env(
            "SYSTEMROOT",
            std::env::var("SYSTEMROOT").unwrap_or_default(),
        )
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("GEEKCLI_SITE", "www.test.local")
        .env("GEEKCLI_API_KEY", "rg_live_k")
        .env("GEEKCLI_BASE_URL", server.url())
        .env("GEEKCLI_CONFIG_DIR", dir.path());
    c
}

fn parse(out: &[u8]) -> Value {
    serde_json::from_slice(out)
        .unwrap_or_else(|e| panic!("not JSON: {e}\n{}", String::from_utf8_lossy(out)))
}

const REPORT: &str = r#"{"connected":true,"site_url":"https://www.test.local/",
"data_since":"2025-08-01","data_through":"2026-11-08","days_of_data":465,
"last_28_days":{"start":"2026-10-12","end":"2026-11-08","clicks":560,"impressions":11200,"ctr":0.05,"position":9.0,"partial":false},
"previous_28_days":{"start":"2026-09-14","end":"2026-10-11","clicks":280,"impressions":8400,"ctr":0.0333,"position":12.0},
"change":{"clicks_pct":100.0,"impressions_pct":33.3,"ctr_pct":50.0,"position_places_up":3.0},
"last_12_months":{"start":"2025-11-09","end":"2026-11-08","clicks":5400,"impressions":120000,"ctr":0.045,"position":10.2,"partial":false},
"monthly":[],"best_month":{"month":"2026-10","clicks":510},
"traffic_by_page_type":{"start":"2026-10-12","end":"2026-11-08","pages_counted":4,"basis":"...","automatic_share_of_clicks":0.8,
 "groups":[{"type":"seo_fast_track","label":"SEO Fast Track pages","source":"automatic","pages":1,"clicks":300,"impressions":5000}]},
"top_queries":[{"query":"riverside homes for sale","clicks":50,"impressions":1000,"ctr":0.05,"position":4.0}],
"top_pages":[],"sitemap":{"submitted_at":"2026-11-01T00:00:00","last_read_by_google_at":"2026-11-07T00:00:00","urls_listed":6418,"errors":0,"warnings":0},
"platform_seo":[{"id":"canonical","description":"Canonical tags"}],"notes":[],"presenting":"..."}"#;

const KEYWORDS: &str = r#"{"connected":true,"site_url":"https://www.test.local/",
"window":{"start":"2026-10-12","end":"2026-11-08"},
"opportunities":[
 {"kind":"striking_distance","query":"riverside homes for sale","clicks":2,"impressions":900,"position":12.0,"suggestion":"..."},
 {"kind":"no_clicks","page":"/riverside/","type":"area_page","clicks":0,"impressions":400,"position":15.0,"searches":[],
  "edit":{"tool":"area_pages_update","id":7},"suggestion":"..."}],
"queries":[{"query":"riverside homes for sale","clicks":2,"impressions":900,"ctr":0.0022,"position":12.0,"opportunities":["striking_distance"]}],
"pages":[{"url":"https://www.test.local/riverside/","path":"/riverside/","type":"area_page","type_label":"Area pages","source":"written",
 "edit":{"tool":"area_pages_update","id":7},"clicks":0,"impressions":400,"ctr":0.0,"position":15.0,
 "searches":["riverside homes for sale"],"opportunities":["striking_distance","no_clicks"]}],
"opportunity_kinds":{},"notes":[]}"#;

#[test]
fn report_prints_the_document_as_json_and_a_summary_as_a_table() {
    let mut server = Server::new();
    let dir = tempfile::tempdir().unwrap();
    server
        .mock("GET", "/api/v3/seo/report/")
        .with_body(REPORT)
        .expect(2)
        .create();
    let out = cmd(&server, &dir)
        .args(["seo", "report", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(parse(&out)["last_28_days"]["clicks"], 560);

    cmd(&server, &dir)
        .args(["seo", "report", "-o", "table"])
        .assert()
        .success()
        .stdout(predicate::str::contains("560"))
        .stdout(predicate::str::contains("+100.0%"))
        .stdout(predicate::str::contains("+3.0 places up"))
        .stdout(predicate::str::contains("SEO Fast Track pages"))
        .stdout(predicate::str::contains("riverside homes for sale"))
        .stderr(predicate::str::contains(
            "80.0% of the clicks to the top 4 pages",
        ))
        .stderr(predicate::str::contains("best month 2026-10 (510 clicks)"))
        .stderr(predicate::str::contains("Sitemap: 6418 URLs"));
}

#[test]
fn a_site_not_connected_gets_the_message() {
    let mut server = Server::new();
    let dir = tempfile::tempdir().unwrap();
    server
        .mock("GET", "/api/v3/seo/keywords/")
        .with_body(r#"{"connected":false,"status":"connecting","message":"Real Geeks is connecting this site."}"#)
        .create();
    cmd(&server, &dir)
        .args(["seo", "keywords", "-o", "table"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "Real Geeks is connecting this site.",
        ));
}

#[test]
fn keywords_pages_and_opportunities_tables() {
    let mut server = Server::new();
    let dir = tempfile::tempdir().unwrap();
    server
        .mock("GET", "/api/v3/seo/keywords/")
        .with_body(KEYWORDS)
        .expect(3)
        .create();
    cmd(&server, &dir)
        .args(["seo", "keywords", "-o", "table"])
        .assert()
        .success()
        .stdout(predicate::str::contains("striking_distance"))
        .stdout(predicate::str::contains("0.2%"))
        .stderr(predicate::str::contains("2026-10-12 to 2026-11-08"));
    cmd(&server, &dir)
        .args(["seo", "pages", "-o", "table"])
        .assert()
        .success()
        .stdout(predicate::str::contains("area-pages update 7"))
        .stdout(predicate::str::contains("Area pages"));
    cmd(&server, &dir)
        .args(["seo", "opportunities", "-o", "table"])
        .assert()
        .success()
        .stdout(predicate::str::contains("riverside homes for sale"))
        .stdout(predicate::str::contains("/riverside/"))
        .stdout(predicate::str::contains("area-pages update 7"));
}

#[test]
fn page_sends_the_path() {
    let mut server = Server::new();
    let dir = tempfile::tempdir().unwrap();
    server
        .mock("GET", "/api/v3/seo/keywords/")
        .match_query(Matcher::UrlEncoded("path".into(), "/riverside/".into()))
        .with_body(
            r#"{"connected":true,"window":{"start":"2026-10-12","end":"2026-11-08"},"path":"/riverside","page":null,
            "edit":{"tool":"area_pages_update","id":7},
            "searches":[{"query":"riverside homes","clicks":4,"impressions":80,"position":6.0}],"notes":[]}"#,
        )
        .create();
    cmd(&server, &dir)
        .args(["seo", "page", "/riverside/", "-o", "table"])
        .assert()
        .success()
        .stdout(predicate::str::contains("riverside homes"))
        .stderr(predicate::str::contains("Edit with: area-pages update 7"));
}

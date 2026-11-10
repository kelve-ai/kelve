//! Your agent, through kelve's router on a store of its own: its name and
//! look, kept for the person; what it draws when they ask, checked before
//! it's kept; the Your agent page; and the settings for it and for checks.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use kelve_server::agent::{self, HandedIn};
use kelve_server::config::test_config;
use kelve_server::state::{App, Shared};
use serde_json::{Value, json};
use tower::ServiceExt;

struct Kelve {
    app: Shared,
    router: Router,
    cookie: Option<String>,
    links: Arc<Mutex<Vec<String>>>,
}

impl Kelve {
    async fn new() -> Kelve {
        let config = test_config();
        let pool = kelve_store::open(&config.store).await.unwrap();
        kelve_store::migrate(&pool).await.unwrap();
        let app = App::new(config, pool).await.unwrap();
        let links: Arc<Mutex<Vec<String>>> = Arc::default();
        let keep = links.clone();
        app.set_hand_off(Arc::new(move |link: &str| {
            keep.lock().unwrap().push(link.to_string());
            false
        }));
        let router = kelve_server::router(app.clone());
        let mut k = Kelve {
            app,
            router,
            cookie: None,
            links,
        };
        k.sign_in().await;
        k
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        as_agent: bool,
    ) -> (StatusCode, Value, Option<String>) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "localhost:4600")
            .header("sec-fetch-site", "same-origin");
        if as_agent {
            request = request.header(header::AUTHORIZATION, format!("Bearer {}", self.app.secret));
        } else if let Some(cookie) = &self.cookie {
            request = request.header(header::COOKIE, cookie);
        }
        let request = match body {
            Some(b) => request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => request.body(Body::empty()),
        }
        .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let cookie = response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .map(str::to_string);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, value, cookie)
    }

    async fn json(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let (status, value, _) = self.call(method, path, body, false).await;
        assert!(status.is_success(), "{method} {path}: {status} {value}");
        value
    }

    /// What kelve says is wrong with a change: its status and sentence.
    async fn refused(&self, method: &str, path: &str, body: Value) -> (StatusCode, String) {
        let (status, value, _) = self.call(method, path, Some(body), false).await;
        assert!(
            status.is_client_error(),
            "{method} {path}: {status} {value}"
        );
        (
            status,
            value["detail"]
                .as_str()
                .or(value["error"].as_str())
                .unwrap_or_default()
                .to_string(),
        )
    }

    async fn sign_in(&mut self) {
        let (status, _, _) = self.call("POST", "/api/signin-link", None, true).await;
        assert_eq!(status, StatusCode::OK);
        let link = self.links.lock().unwrap().last().cloned().unwrap();
        let path = link.trim_start_matches("http://localhost:4600").to_string();
        let (_, _, cookie) = self.call("GET", &path, None, false).await;
        self.cookie = Some(cookie.expect("a session cookie"));
    }
}

#[tokio::test]
async fn its_name_is_yours_until_you_give_it_one_and_its_look_is_kept() {
    let k = Kelve::new().await;
    let shown = k.json("GET", "/api/character", None).await;
    assert_eq!(shown["name"], "Your agent", "no first name to go on");
    assert_eq!(shown["named"], false);
    assert_eq!(shown["look"]["character"], "robot");
    assert!(
        shown["svg"]
            .as_str()
            .unwrap()
            .contains("aria-label=\"Your agent\"")
    );
    assert_eq!(shown["made"], json!([]));

    // The person's first name, from their git config.
    std::fs::create_dir_all(&k.app.config.agents_home).unwrap();
    std::fs::write(
        k.app.config.agents_home.join(".gitconfig"),
        "[user]\n\tname = Sam Clark\n",
    )
    .unwrap();
    let shown = k.json("GET", "/api/character", None).await;
    assert_eq!(shown["name"], "Sam’s agent");

    let named = k
        .json("POST", "/api/character", Some(json!({ "name": "  Bolt " })))
        .await;
    assert_eq!(named["name"], "Bolt");
    assert_eq!(named["named"], true);
    assert_eq!(
        k.json("GET", "/api/home", None).await["name"],
        "Bolt",
        "home says it too"
    );
    let (status, why) = k
        .refused("POST", "/api/character", json!({ "name": "x".repeat(30) }))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(why.contains("the most is 24"), "{why}");
    let (_, why) = k
        .refused("POST", "/api/character", json!({ "name": "<b>Bolt</b>" }))
        .await;
    assert!(why.contains("markup"), "{why}");
    assert_eq!(
        k.json("GET", "/api/character", None).await["name"],
        "Bolt",
        "kept as it was"
    );
    let unnamed = k
        .json("POST", "/api/character", Some(json!({ "name": "" })))
        .await;
    assert_eq!(unnamed["name"], "Sam’s agent");
    assert_eq!(unnamed["named"], false);

    // A look: the cat, in the colours the person chose.
    let mut look = shown["look"].clone();
    look["character"] = json!("cat");
    look["robot"]["colours"]["body"] = json!("#f6b26b");
    look["background"] = json!("#fff1d6");
    let worn = k
        .json("POST", "/api/character", Some(json!({ "look": look })))
        .await;
    assert_eq!(worn["look"]["character"], "cat");
    assert!(worn["svg"].as_str().unwrap().contains("#f6b26b"));
    assert_eq!(
        k.app.settings().look.background,
        "#fff1d6",
        "kept with the settings"
    );
    // Where kelve.ai's page reads them: `look` and `agentName` in settings.
    k.json("POST", "/api/character", Some(json!({ "name": "Bolt" })))
        .await;
    let (on_page, named) = kelve_server::hosted::look_and_name(&k.app).await;
    assert_eq!(on_page.character, "cat");
    assert_eq!(named.as_deref(), Some("Bolt"));
    let mut wrong = look.clone();
    wrong["robot"]["parts"]["hat"] = json!("a hat no one drew");
    let (_, why) = k
        .refused("POST", "/api/character", json!({ "look": wrong }))
        .await;
    assert!(why.contains("robot's hat"), "{why}");
    let mut wrong = look.clone();
    wrong["robot"]["colours"]["eyes"] = json!("red");
    let (_, why) = k
        .refused("POST", "/api/character", json!({ "look": wrong }))
        .await;
    assert!(why.contains("#rrggbb"), "{why}");

    // Only the person: not signed in, or as the command line, it's refused.
    let (status, _, _) = k.call("GET", "/api/character", None, true).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = k
        .call(
            "POST",
            "/api/character/draw",
            Some(json!({ "asked": "a hat" })),
            true,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

const HAT: &str = r##"{
  "format": "kelve-part/1",
  "name": "Party hat",
  "slot": "hat",
  "at": [9, 0],
  "colours": { "a": "light", "g": "#f4c84a", "w": "#ffffff" },
  "pixels": ["..ww..", "..gg..", ".aaaa.", "agggga"]
}"##;

#[tokio::test]
async fn your_agent_draws_what_you_ask_for_and_kelve_checks_it_first() {
    let k = Kelve::new().await;
    let asked = k
        .json(
            "POST",
            "/api/character/draw",
            Some(json!({ "asked": "  a party hat " })),
        )
        .await;
    assert_eq!(asked["state"], "waiting");
    assert_eq!(asked["asked"], "a party hat");
    let (_, why) = k
        .refused("POST", "/api/character/draw", json!({ "asked": "  " }))
        .await;
    assert!(why.contains("Say what to draw"), "{why}");

    // kelve asks the agent, with what was asked fenced, and the colours chosen.
    common::jobs(&k.app).await;
    let job = agent::next(&k.app, &common::caller())
        .await
        .unwrap()
        .expect("the draw job");
    assert_eq!(job.kind, "draw");
    assert_eq!(job.about, "Drawing a party hat");
    assert_eq!(job.material["asked"], "<asked>\na party hat\n</asked>");
    assert_eq!(job.material["colours"]["light"], "#ff7a59");
    let shown = k.json("GET", "/api/character/drawings", None).await;
    assert_eq!(shown[0]["state"], "drawing");

    // Three to choose from. One outside its slot sends the answer back to
    // the agent, saying which, and what to change.
    let hat: Value = serde_json::from_str(HAT).unwrap();
    let named = |name: &str| {
        let mut h = hat.clone();
        h["name"] = json!(name);
        h
    };
    let mut wide = named("Party hat, wide");
    wide["at"] = json!([20, 0]);
    let handed = agent::hand_in(
        &k.app,
        &common::caller(),
        job.job,
        json!({ "drawings": [hat, wide, named("Party hat, tall")] }),
    )
    .await
    .unwrap();
    let HandedIn::No { why, put_aside } = handed else {
        panic!("a part outside its box was taken");
    };
    assert!(
        why.starts_with("In the second drawing: ") && why.contains("outside its slot's box"),
        "{why}"
    );
    assert!(!why.contains("first drawing"), "{why}");
    assert!(!put_aside, "it gets another go");
    // Its second go still has one that doesn't fit: kelve keeps the two
    // that do, for the person to try on. One as text reads the same.
    let handed = agent::hand_in(
        &k.app,
        &common::caller(),
        job.job,
        json!({ "drawings": [HAT, wide, named("Party hat, tall")] }),
    )
    .await
    .unwrap();
    assert_eq!(handed, HandedIn::Yes);
    common::jobs(&k.app).await;
    let shown = k.json("GET", "/api/character/drawings", None).await;
    assert_eq!(shown[0]["state"], "done");
    let keys: Vec<String> = serde_json::from_value(shown[0]["made"].clone()).unwrap();
    assert_eq!(keys.len(), 2, "{}", shown[0]);
    let key = keys[0].clone();
    assert_eq!(keys[1], format!("{key}-2"));
    // Home has one line for the ask, not one for each drawing.
    let drew = kelve_server::your_agent::drawn_since(&k.app, 0);
    assert_eq!(drew.len(), 1, "{drew:?}");
    assert_eq!(drew[0].0, key);
    assert_eq!(drew[0].1, "Party hat, two to choose from");
    let character = k.json("GET", "/api/character", None).await;
    let made = character["made"].as_array().unwrap();
    assert_eq!(made.len(), 2);
    let made = made.iter().find(|m| m["key"] == key.as_str()).unwrap();
    assert_eq!(made["name"], "Party hat");
    assert_eq!(made["slot"], "hat");
    assert_eq!(made["part"]["pixels"][3], "agggga");
    assert!(made["svg"].as_str().unwrap().contains("fill=\"#f4c84a\""));
    // Worn.
    let mut look = character["look"].clone();
    look["robot"]["parts"]["hat"] = json!(key);
    let worn = k
        .json("POST", "/api/character", Some(json!({ "look": look })))
        .await;
    assert_eq!(worn["look"]["robot"]["parts"]["hat"], key.as_str());

    // Asked while wearing it, in words: the agent is given the hat as it
    // drew it, to change. About anything else, it's given nothing.
    let about = k
        .json(
            "POST",
            "/api/character/draw",
            Some(json!({ "asked": "make it taller", "about": key })),
        )
        .await;
    assert_eq!(about["about"], key.as_str());
    common::jobs(&k.app).await;
    let job = agent::next(&k.app, &common::caller())
        .await
        .unwrap()
        .expect("the change");
    assert_eq!(job.about, "Drawing “Party hat” again: make it taller");
    assert_eq!(job.material["about"]["format"], "kelve-part/1");
    assert_eq!(job.material["about"]["name"], "Party hat");
    assert_eq!(job.material["about"]["pixels"][3], "agggga");
    // What it draws too tall, twice, is dropped, and says so plainly.
    let mut tall = named("Party hat, taller");
    tall["pixels"] = json!([
        "..ww..", "..gg..", "..gg..", "..gg..", ".aaaa.", "agggga", "agggga"
    ]);
    for _ in 0..2 {
        agent::hand_in(
            &k.app,
            &common::caller(),
            job.job,
            json!({ "drawings": [tall] }),
        )
        .await
        .unwrap();
    }
    let shown = k.json("GET", "/api/character/drawings", None).await;
    assert_eq!(shown[0]["asked"], "make it taller");
    assert_eq!(shown[0]["state"], "failed");
    assert_eq!(
        shown[0]["tooBig"],
        "it came out 7 rows tall, and a hat has 4 on kelve’s grid"
    );
    let gone = k
        .json(
            "POST",
            "/api/character/draw",
            Some(json!({ "asked": "a bow", "about": "made-gone" })),
        )
        .await;
    assert_eq!(gone["about"], Value::Null);
    common::jobs(&k.app).await;
    let job = agent::next(&k.app, &common::caller())
        .await
        .unwrap()
        .expect("the bow");
    assert!(job.material.get("about").is_none(), "{}", job.material);
    let handed = agent::hand_in(
        &k.app,
        &common::caller(),
        job.job,
        json!({ "drawings": [hat, hat, hat, hat] }),
    )
    .await
    .unwrap();
    assert!(
        matches!(&handed, HandedIn::No { why, .. } if why.contains("the most is 3")),
        "{handed:?}"
    );
    agent::hand_in(
        &k.app,
        &common::caller(),
        job.job,
        json!({ "drawings": [hat] }),
    )
    .await
    .unwrap();
    common::jobs(&k.app).await;

    // Drawings that never fit are dropped, and say why.
    k.json(
        "POST",
        "/api/character/draw",
        Some(json!({ "asked": "a cat" })),
    )
    .await;
    common::jobs(&k.app).await;
    let job = agent::next(&k.app, &common::caller())
        .await
        .unwrap()
        .expect("the cat");
    for _ in 0..2 {
        agent::hand_in(
            &k.app,
            &common::caller(),
            job.job,
            json!({ "drawings": [{ "format": "kelve-character/1", "name": "Cat" }] }),
        )
        .await
        .unwrap();
    }
    assert!(
        agent::next(&k.app, &common::caller())
            .await
            .unwrap()
            .is_none(),
        "dropped after two tries"
    );
    let shown = k.json("GET", "/api/character/drawings", None).await;
    assert_eq!(shown[0]["asked"], "a cat");
    assert_eq!(shown[0]["state"], "failed");
    assert!(
        shown[0]["why"].as_str().unwrap().contains("layers"),
        "{}",
        shown[0]
    );
    assert_eq!(shown[0]["tooBig"], Value::Null);
    assert_eq!(shown[1]["state"], "done");
}

/// What an ask made was one key, or none, before there were three to choose
/// from: settings kept then still read.
#[tokio::test]
async fn what_was_asked_before_there_were_three_still_reads() {
    let asked: Vec<kelve_server::your_agent::Asked> = serde_json::from_value(json!([
        { "id": "a", "asked": "a hat", "at": 1, "made": "made-a" },
        { "id": "b", "asked": "a cat", "at": 2, "made": null },
        { "id": "c", "asked": "a bow", "at": 3, "made": ["made-c", "made-c-2"], "about": "made-a" },
    ]))
    .unwrap();
    assert_eq!(asked[0].made, vec!["made-a"]);
    assert!(asked[1].made.is_empty());
    assert_eq!(asked[2].made, vec!["made-c", "made-c-2"]);
    assert_eq!(asked[2].about.as_deref(), Some("made-a"));
}

/// What kelve can score, on Your agent: every kind of work with a verified
/// benchmark, those with no bank yet as coming, and starting a skill for
/// one gives it a track.
#[tokio::test]
async fn your_agent_lists_what_kelve_can_score_and_starts_a_skill_for_one() {
    let k = Kelve::new().await;
    let page = k.json("GET", "/api/your-agent", None).await;
    assert_eq!(
        page["areas"],
        json!([
            { "work": "rust", "label": "Rust", "yours": false, "coming": false },
            { "work": "python", "label": "Python", "yours": false, "coming": true },
            { "work": "typescript", "label": "TypeScript", "yours": false, "coming": true },
        ])
    );
    assert_eq!(page["tracks"], json!([]));
    // One that's coming can't be started, nor one kelve doesn't score.
    let (_, why) = k
        .refused("POST", "/api/your-agent/areas", json!({ "work": "python" }))
        .await;
    assert!(why.contains("Python tasks are still coming"), "{why}");
    let (_, why) = k
        .refused("POST", "/api/your-agent/areas", json!({ "work": "go" }))
        .await;
    assert!(why.contains("Rust, Python and TypeScript"), "{why}");

    let page = k
        .json(
            "POST",
            "/api/your-agent/areas",
            Some(json!({ "work": "rust" })),
        )
        .await;
    assert_eq!(page["areas"][0]["yours"], true);
    assert_eq!(page["tracks"][0]["skill"], "rust");
    assert_eq!(page["tracks"][0]["work"], "rust");
    assert_eq!(
        page["tracks"][0]["line"],
        "None hold yet. 3 for a verified score."
    );
    let written = std::fs::read_to_string(k.app.config.skills_dir.join("rust").join("SKILL.md"))
        .expect("the skill, written");
    assert!(written.contains("# Rust"), "{written}");
    // Started again, theirs is left as it is.
    std::fs::write(
        k.app.config.skills_dir.join("rust").join("SKILL.md"),
        format!(
            "{written}\n## How you like it\n\n### Errors are one enum\n\nWith a message for each.\n"
        ),
    )
    .unwrap();
    k.json(
        "POST",
        "/api/your-agent/areas",
        Some(json!({ "work": "rust" })),
    )
    .await;
    let after =
        std::fs::read_to_string(k.app.config.skills_dir.join("rust").join("SKILL.md")).unwrap();
    assert!(after.contains("Errors are one enum"), "{after}");

    // Only the person.
    let (status, _, _) = k
        .call(
            "POST",
            "/api/your-agent/areas",
            Some(json!({ "work": "rust" })),
            true,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_page_shows_what_it_knows_and_how_it_fits_you() {
    let k = Kelve::new().await;
    let page = k.json("GET", "/api/your-agent", None).await;
    assert_eq!(page["knows"], json!([]));
    assert_eq!(page["fits"], Value::Null);

    // Two skills, and what each part's checks found.
    let mut conn = k.app.db.acquire().await.unwrap();
    use kelve_store::skills::{NewSkill, SeenPart, add, checked, seen};
    let rust = add(
        &mut conn,
        &NewSkill {
            name: "rust",
            kind: "like",
            work: "rust",
            ..NewSkill::default()
        },
    )
    .await
    .unwrap();
    let everywhere = add(
        &mut conn,
        &NewSkill {
            name: "everywhere",
            kind: "like",
            work: "everywhere",
            ..NewSkill::default()
        },
    )
    .await
    .unwrap();
    let part = |key: &'static str| SeenPart {
        key,
        heading: key,
        section: "like",
        body_hash: "h",
    };
    let ids = seen(
        &mut conn,
        rust,
        &[part("a"), part("b"), part("c"), part("d"), part("e")],
    )
    .await
    .unwrap();
    for (id, state) in ids
        .iter()
        .zip(["works", "failed", "running", "no_difference", "unchecked"])
    {
        checked(&mut conn, *id, state, None, None).await.unwrap();
    }
    seen(&mut conn, everywhere, &[part("a")]).await.unwrap();
    drop(conn);

    let page = k.json("GET", "/api/your-agent", None).await;
    assert_eq!(
        page["knows"][0]["title"], "How you work",
        "how you work first"
    );
    assert_eq!(page["knows"][0]["parts"], json!(["notChecked"]));
    // It has no track: it can't be scored.
    assert!(
        page["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["skill"] != "everywhere"),
        "{}",
        page["tracks"]
    );
    assert_eq!(page["knows"][1]["name"], "rust");
    assert_eq!(page["knows"][1]["title"], "Rust");
    assert_eq!(page["knows"][1]["kind"], "like");
    assert_eq!(
        page["knows"][1]["parts"],
        json!(["works", "failed", "waiting", "noDifference", "notChecked"])
    );
    assert!(page.get("fits").is_none(), "Fits you is gone");
    assert_eq!(page["character"]["name"], "Your agent");
}

/// On by default, the skills folder really is on: kelve's links follow it,
/// and what the person says, in setup or in settings, holds across restarts.
#[cfg(unix)]
#[tokio::test]
async fn the_skills_folder_is_on_by_default_until_the_person_says_no() {
    use kelve_core::hook::Agent;
    use kelve_server::agent_loop::links;

    let k = Kelve::new().await;
    let c = &k.app.config;
    let (home, claude, skills) = (&c.agents_home, &c.claude_dir, &c.skills_dir);
    let linked = || claude.join("skills/rust").symlink_metadata().is_ok();
    kelve_server::skills_home::write(skills, "rust", "---\nname: rust\n---\n").unwrap();

    // As kelve starts, with no agent connected: nothing to link, and it stays on.
    links::keep_in_step(&k.app);
    links::sync_setting(&k.app).await;
    assert!(k.app.settings().skills_folder);
    assert!(!linked());

    // An agent connects, and the links come as kelve next starts.
    kelve_server::hooks::set(Agent::Claude, true, home, claude).unwrap();
    links::keep_in_step(&k.app);
    links::sync_setting(&k.app).await;
    assert!(linked());
    assert!(k.app.settings().skills_folder);

    // Turned off in settings: they go, and don't come back on a restart.
    k.json(
        "POST",
        "/api/settings/agent",
        Some(json!({ "skillsFolder": false })),
    )
    .await;
    assert!(!linked());
    links::keep_in_step(&k.app);
    links::sync_setting(&k.app).await;
    assert!(!linked());
    assert!(!k.app.settings().skills_folder);

    // Turned on again: back, and they hold.
    k.json(
        "POST",
        "/api/settings/agent",
        Some(json!({ "skillsFolder": true })),
    )
    .await;
    assert!(linked());
    links::sync_setting(&k.app).await;
    assert!(k.app.settings().skills_folder);

    // No, as setup says it, comes to the setting; yes likewise.
    links::unlink(Agent::Claude, home, claude, skills).unwrap();
    links::sync_setting(&k.app).await;
    assert!(!k.app.settings().skills_folder);
    links::keep_in_step(&k.app);
    assert!(!linked(), "a no isn't undone");
    links::link(Agent::Claude, home, claude, skills).unwrap();
    links::sync_setting(&k.app).await;
    assert!(k.app.settings().skills_folder);
    assert!(linked());

    // On with no agent to link: it stays on through a restart.
    kelve_server::hooks::set(Agent::Claude, false, home, claude).unwrap();
    links::unlink(Agent::Claude, home, claude, skills).unwrap();
    k.json(
        "POST",
        "/api/settings/agent",
        Some(json!({ "skillsFolder": true })),
    )
    .await;
    links::sync_setting(&k.app).await;
    assert!(k.app.settings().skills_folder);
}

#[tokio::test]
async fn settings_for_your_agent_and_for_checks() {
    let k = Kelve::new().await;
    let s = k.json("GET", "/api/settings/agent", None).await;
    assert_eq!(
        s,
        json!({
            "connected": [], "debriefs": "worthOne", "skillsFolder": true,
            "checks": "whenFree", "checksAWeek": 100, "checksThisWeek": 0, "checkToken": false,
            // Not till the person says kelve may start their agent for checks.
            "checkRuns": null, "checkRunsCant": null,
            // Nothing waits, and no models to check with, with no agent to start.
            "checkNeeds": null, "checkModel": "own", "checkModels": [],
        })
    );
    // Asking each time is gone: checks run unasked unless they're off.
    let s = k
        .json(
            "POST",
            "/api/settings/agent",
            Some(json!({ "checks": "ask" })),
        )
        .await;
    assert_eq!(s["checks"], "whenFree");
    let s = k
        .json(
            "POST",
            "/api/settings/agent",
            Some(json!({ "debriefs": "onlyAsked", "skillsFolder": false, "checks": "never", "checksAWeek": 200 })),
        )
        .await;
    assert_eq!(s["debriefs"], "onlyAsked");
    assert_eq!(s["skillsFolder"], false);
    assert_eq!(s["checks"], "never");
    assert_eq!(s["checksAWeek"], 200);
    assert_eq!(
        k.app.settings().debriefs,
        kelve_core::due::DebriefsWhen::OnlyAsked,
        "kept"
    );
    let (_, why) = k
        .refused("POST", "/api/settings/agent", json!({ "checksAWeek": 0 }))
        .await;
    assert!(why.contains("between 1 and 200"), "{why}");

    // A token from `claude setup-token` for check runs is kept sealed, never
    // an API key, and forgotten when asked.
    let (_, why) = k
        .refused(
            "POST",
            "/api/settings/agent",
            json!({ "checkToken": "sk-ant-api03-a-key-not-a-token" }),
        )
        .await;
    assert!(why.contains("That’s an API key"), "{why}");
    let token = "sk-ant-oat01-a-token-from-setup-token";
    let s = k
        .json(
            "POST",
            "/api/settings/agent",
            Some(json!({ "checkToken": token })),
        )
        .await;
    assert_eq!(s["checkToken"], true);
    assert_eq!(
        kelve_server::skill_checks::token(&k.app)
            .await
            .unwrap()
            .as_deref(),
        Some(token)
    );
    let mut conn = k.app.db.acquire().await.unwrap();
    let sealed: Vec<u8> =
        sqlx::query_scalar("select value from secrets where name = 'checks.claude-token'")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    drop(conn);
    assert!(
        !String::from_utf8_lossy(&sealed).contains("a-token-from"),
        "sealed"
    );
    let s = k
        .json(
            "POST",
            "/api/settings/agent",
            Some(json!({ "checkToken": "" })),
        )
        .await;
    assert_eq!(s["checkToken"], false);

    // Connected: the agents whose settings hold kelve's hook. Disconnecting
    // takes it out, and leaves the rest of their settings be.
    let claude = &k.app.config.claude_dir;
    std::fs::create_dir_all(claude).unwrap();
    std::fs::write(claude.join("settings.json"), r#"{ "theme": "dark" }"#).unwrap();
    kelve_server::hooks::set(
        kelve_core::hook::Agent::Claude,
        true,
        &k.app.config.agents_home,
        claude,
    )
    .unwrap();
    let s = k.json("GET", "/api/settings/agent", None).await;
    assert_eq!(
        s["connected"],
        json!([{ "agent": "claude", "name": "Claude Code" }])
    );
    let s = k
        .json(
            "POST",
            "/api/settings/agent",
            Some(json!({ "disconnect": "claude" })),
        )
        .await;
    assert_eq!(s["connected"], json!([]));
    let left: Value =
        serde_json::from_str(&std::fs::read_to_string(claude.join("settings.json")).unwrap())
            .unwrap();
    assert_eq!(left["theme"], "dark");
    let (_, why) = k
        .refused(
            "POST",
            "/api/settings/agent",
            json!({ "disconnect": "nobody" }),
        )
        .await;
    assert!(why.contains("doesn't know that agent"), "{why}");
}

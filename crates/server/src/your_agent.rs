//! Your agent (docs/skills.md, "Your agent, as a character"): its name, how
//! it looks, the parts and characters it drew for the person, what it knows,
//! and the settings for it and for skill checks. All of it is kept with the
//! person's settings: there's no table for it.
//!
//! The person asks their agent to draw something with the `draw` job: kelve
//! keeps what they asked, queues `v2jobs::DRAW`, and that job asks the agent
//! for three to choose from, with what they asked fenced, the colours they
//! chose, and, when they asked while wearing something it drew, that
//! drawing, which what they asked may be a change to. kelve checks each
//! drawing (`core::character`) as they're handed in; an answer with one
//! that doesn't fit goes back to the agent once, with what to change, and
//! after that kelve keeps those that fit, for the person to try on. With
//! none that fits, the ask is dropped, and says why.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{Datelike, Duration, TimeZone, Utc};
use kelve_core::character::{
    self as core, CHARACTER_FORMAT, Character, Drawing, Look, MOST_DRAWINGS, MOST_NAME, Move,
    PART_FORMAT, Part, default_name, name_problem,
};
use kelve_core::first_skill;
use kelve_core::hook::Agent;
use kelve_core::hosted::HeldPart;
use kelve_core::instructions::DRAW;
use kelve_core::skills::SectionKind;
use kelve_core::skills::runs;
use kelve_core::skills::{SkillKind, WorkKind};
use kelve_core::time::Timestamp;
use kelve_core::views::{
    AgentSettings, AgentSettingsIn, CharacterIn, CharacterView, CheckModel, ConnectedAgent, DrawIn,
    DrawingState, DrawingView, FirstSkillView, HoldsOn, KnowsRow, MadeView, OfferedPart, PartCheck,
    ScoredArea, ServerEvent, SkillTrack, StartAreaIn, YourAgentView,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::{self, Ask, Priority, Resume};
use crate::error::{ApiError, ApiResult};
use crate::pipeline::{self, Then};
use crate::state::Shared;
use crate::v2jobs;

/// The most drawings asked for that are remembered, and the most parts and
/// characters kept from what the agent drew, three an ask: the oldest go
/// first.
const MOST_ASKED: usize = 20;
const MOST_MADE: usize = MOST_ASKED * MOST_DRAWINGS;
/// The longest thing to ask the agent to draw, in characters.
const MOST_ASKED_CHARS: usize = 200;

/// What the person's agent drew for them, and the drawings they asked for:
/// kept in their settings under `drawn`, beside `look` and `agentName`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Drawn {
    pub parts: BTreeMap<String, MadePart>,
    pub characters: BTreeMap<String, MadeCharacter>,
    pub asked: Vec<Asked>,
}

/// What kelve keeps of the person's agent, read from their settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// The name the person gave it; none until they do.
    pub name: Option<String>,
    pub look: Look,
    /// What the agent drew, by key.
    pub parts: BTreeMap<String, MadePart>,
    pub characters: BTreeMap<String, MadeCharacter>,
    /// The drawings the person asked for, the oldest first.
    pub asked: Vec<Asked>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MadePart {
    pub part: Part,
    /// When it was kept, in ms.
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MadeCharacter {
    pub character: Character,
    pub at: i64,
}

/// A drawing the person asked for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub id: String,
    /// What they asked, secrets stripped.
    pub asked: String,
    pub at: i64,
    /// What it made, by key, once it's kept: up to three to choose from.
    /// Before there were three, one key or none.
    #[serde(default, deserialize_with = "one_or_many")]
    pub made: Vec<String>,
    /// What the agent drew before that the person wore as they asked, by
    /// key: what they asked may be a change to it.
    #[serde(default)]
    pub about: Option<String>,
    /// Why nothing it drew fitted, for the person, when it came out too
    /// big (`core::too_big`).
    #[serde(default)]
    pub too_big: Option<String>,
}

/// What an ask made, as it's kept now, a list of keys, or as it was kept
/// before, one key or none.
fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Made {
        Many(Vec<String>),
        One(Option<String>),
    }
    Ok(match Made::deserialize(d)? {
        Made::Many(keys) => keys,
        Made::One(key) => key.into_iter().collect(),
    })
}

impl Kept {
    /// What's kept, from the person's settings.
    pub fn of(s: &crate::settings::Settings) -> Kept {
        Kept {
            name: s.agent_name.clone(),
            look: s.look.clone(),
            parts: s.drawn.parts.clone(),
            characters: s.drawn.characters.clone(),
            asked: s.drawn.asked.clone(),
        }
    }

    /// Puts what's kept back in the person's settings.
    fn put(self, s: &mut crate::settings::Settings) {
        s.agent_name = self.name;
        s.look = self.look;
        s.drawn = Drawn {
            parts: self.parts,
            characters: self.characters,
            asked: self.asked,
        };
    }

    /// What the agent drew, as `core::character` reads it.
    pub fn made(&self) -> (BTreeMap<String, Part>, BTreeMap<String, Character>) {
        (
            self.parts
                .iter()
                .map(|(k, m)| (k.clone(), m.part.clone()))
                .collect(),
            self.characters
                .iter()
                .map(|(k, m)| (k.clone(), m.character.clone()))
                .collect(),
        )
    }
}

/// Changes what's kept of the person's agent, and saves it, one change at a
/// time (`App::update_settings`). A new look or name goes to their page on
/// kelve.ai too, if it's published.
async fn change<T>(app: &Shared, f: impl FnOnce(&mut Kept) -> ApiResult<T>) -> ApiResult<T> {
    let mut out = None;
    let mut changed = false;
    app.update_settings(|settings| {
        let mut kept = Kept::of(settings);
        let before = (kept.look.clone(), kept.name.clone());
        out = Some(f(&mut kept)?);
        changed = before != (kept.look.clone(), kept.name.clone());
        kept.put(settings);
        Ok(())
    })
    .await?;
    let out = out.ok_or_else(|| ApiError::internal("the change to your agent wasn't made"))?;
    app.publish(ServerEvent::Settings);
    if changed {
        let app = app.clone();
        tokio::spawn(async move { crate::hosted::character_changed(&app).await });
    }
    Ok(out)
}

/// What the agent drew since `since` (ms), for home's timeline: its key,
/// its name, whether it's a whole character, and when it was kept. An ask
/// that brought several to choose from is one line, not one each: named
/// for what they are, with how many, "Wizard hat, three to choose from".
pub fn drawn_since(app: &Shared, since: i64) -> Vec<(String, String, bool, i64)> {
    let k = Kept::of(&app.settings());
    let parts = k
        .parts
        .iter()
        .map(|(key, m)| (key.clone(), m.part.name.clone(), false, m.at));
    let characters = k
        .characters
        .iter()
        .map(|(key, m)| (key.clone(), m.character.name.clone(), true, m.at));
    // By the ask each came from, whose key the first has, in the order drawn.
    let mut asks: BTreeMap<String, Vec<(String, String, bool, i64)>> = BTreeMap::new();
    for d in parts.chain(characters).filter(|d| d.3 >= since) {
        asks.entry(ask_of(&d.0).to_string()).or_default().push(d);
    }
    asks.into_values()
        .filter_map(|mut drawn| {
            drawn.sort_by(|a, b| a.0.cmp(&b.0));
            let n = drawn.len();
            let (key, name, whole, at) = drawn.into_iter().next()?;
            let what = name.split(',').next().unwrap_or(&name).trim().to_string();
            Some(match n {
                1 => (key, name, whole, at),
                2 => (key, format!("{what}, two to choose from"), whole, at),
                3 => (key, format!("{what}, three to choose from"), whole, at),
                n => (key, format!("{what}, {n} to choose from"), whole, at),
            })
        })
        .collect()
}

/// The key of the first drawing of the ask a drawing came from: `made-<id>`
/// for `made-<id>` itself, and for `made-<id>-2` and `made-<id>-3`.
fn ask_of(key: &str) -> &str {
    match key.match_indices('-').nth(1) {
        Some((at, _)) => &key[..at],
        None => key,
    }
}

/// What the person's agent drew, as `core::character` reads it: for its page.
pub fn made(app: &Shared) -> (BTreeMap<String, Part>, BTreeMap<String, Character>) {
    Kept::of(&app.settings()).made()
}

// ---------------------------------------------------------------- the name

/// The person's first name, as their git config gives it, or their account
/// on the computer, if either does: for their agent's name until they give
/// it one.
pub fn first_name(home: &Path) -> Option<String> {
    let from_git = [home.join(".gitconfig"), home.join(".config/git/config")]
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .find_map(|text| git_user_name(&text));
    from_git.or_else(|| account_name(home)).and_then(|full| {
        let first = full.split_whitespace().next()?.to_string();
        // A name, not a login or an address.
        (first.chars().next()?.is_alphabetic() && !first.contains(['@', '/', '\\']))
            .then_some(first)
    })
}

/// `user.name` in a git config file.
fn git_user_name(text: &str) -> Option<String> {
    let mut in_user = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_user = line
                .trim_start_matches('[')
                .trim_end_matches(']')
                .trim()
                .eq_ignore_ascii_case("user");
            continue;
        }
        if !in_user {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("name") {
            let value = value.trim().trim_matches('"').trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// The full name of the account kelve runs as, where the system keeps one
/// in `/etc/passwd`: only for the person's own home, never a test's.
fn account_name(home: &Path) -> Option<String> {
    let real = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    if real != home {
        return None;
    }
    let user = std::env::var("USER").ok()?;
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|line| {
        let fields: Vec<&str> = line.split(':').collect();
        (fields.first() == Some(&user.as_str()))
            .then(|| {
                fields
                    .get(4)
                    .and_then(|g| g.split(',').next())
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            })
            .filter(|n| !n.is_empty())
    })
}

/// The agent's name: the one given, or "Sam’s agent"; and whether it was given.
fn name(app: &Shared, kept: &Kept) -> (String, bool) {
    match &kept.name {
        Some(n) => (n.clone(), true),
        None => (
            default_name(&first_name(&app.config.agents_home).unwrap_or_default()),
            false,
        ),
    }
}

/// The agent's name as it's shown: the one given, or "Sam’s agent".
pub fn shown_name(app: &Shared) -> String {
    name(app, &Kept::of(&app.settings())).0
}

// ---------------------------------------------------------------- views

fn timestamp(ms: i64) -> Timestamp {
    Timestamp(
        Utc.timestamp_millis_opt(ms)
            .single()
            .unwrap_or_else(Utc::now),
    )
}

/// The person's agent as a character.
pub fn view(app: &Shared) -> CharacterView {
    let kept = &Kept::of(&app.settings());
    let (parts, characters) = kept.made();
    let (name, named) = name(app, kept);
    let svg = kept.look.svg(&parts, &characters, Move::Idle, &name, false);
    let mut made: Vec<MadeView> = kept
        .parts
        .iter()
        .map(|(key, m)| {
            // A part on its own: the robot as the person has it, wearing it.
            let mut look = kept.look.clone();
            look.character = "robot".into();
            look.robot.parts.set(m.part.slot, key);
            MadeView {
                key: key.clone(),
                name: m.part.name.clone(),
                slot: Some(m.part.slot),
                svg: look.svg(&parts, &characters, Move::Still, &m.part.name, false),
                at: timestamp(m.at),
                part: Some(m.part.clone()),
                character: None,
            }
        })
        .chain(kept.characters.iter().map(|(key, m)| {
            let look = Look {
                character: key.clone(),
                ..kept.look.clone()
            };
            MadeView {
                key: key.clone(),
                name: m.character.name.clone(),
                slot: None,
                svg: look.svg(&parts, &characters, Move::Still, &m.character.name, false),
                at: timestamp(m.at),
                part: None,
                character: Some(m.character.clone()),
            }
        }))
        .collect();
    made.sort_by(|a, b| b.at.0.cmp(&a.at.0).then_with(|| a.key.cmp(&b.key)));
    CharacterView {
        name,
        named,
        look: kept.look.clone(),
        svg,
        made,
    }
}

/// Changes the agent's name or how it looks.
pub async fn set(app: &Shared, change_in: CharacterIn) -> ApiResult<CharacterView> {
    change(app, |kept| {
        if let Some(name) = change_in.name {
            let name = name.trim();
            kept.name = if name.is_empty() {
                None
            } else {
                if let Some(problem) = name_problem(name) {
                    return Err(ApiError::bad_request(problem));
                }
                Some(name.chars().take(MOST_NAME).collect())
            };
        }
        if let Some(look) = change_in.look {
            let (parts, characters) = kept.made();
            if let Some(problem) = look.problem(&parts, &characters) {
                return Err(ApiError::bad_request(problem));
            }
            kept.look = look;
        }
        Ok(())
    })
    .await?;
    Ok(view(app))
}

// ---------------------------------------------------------------- drawing

fn ask_key(id: &str) -> String {
    format!("draw:{id}")
}

/// Asks the person's agent to draw something: kept, and queued.
pub async fn draw(app: &Shared, asked: DrawIn) -> ApiResult<DrawingView> {
    let text = kelve_core::redact::redact(asked.asked.trim());
    if text.is_empty() {
        return Err(ApiError::bad_request(
            "Say what to draw: a party hat, say, or a cat.",
        ));
    }
    if text.chars().count() > MOST_ASKED_CHARS {
        return Err(ApiError::bad_request(format!(
            "That's longer than your agent needs. Say what to draw in under {MOST_ASKED_CHARS} characters."
        )));
    }
    let id = crate::crypto::install_id()[..12].to_string();
    let mut asked = Asked {
        id: id.clone(),
        asked: text,
        at: kelve_store::now(),
        made: Vec::new(),
        about: asked.about,
        too_big: None,
    };
    let kept = &mut asked;
    change(app, move |k| {
        // Only about something the agent drew that's still kept.
        kept.about = kept
            .about
            .take()
            .filter(|key| k.parts.contains_key(key) || k.characters.contains_key(key));
        k.asked.push(kept.clone());
        // The oldest go first, finished or not.
        let over = k.asked.len().saturating_sub(MOST_ASKED);
        k.asked.drain(..over);
        Ok(())
    })
    .await?;
    v2jobs::queue(app, v2jobs::DRAW, &id, json!({ "id": id })).await?;
    Ok(DrawingView {
        id,
        asked: asked.asked,
        state: DrawingState::Waiting,
        made: Vec::new(),
        about: asked.about,
        why: None,
        too_big: None,
        at: timestamp(asked.at),
    })
}

/// The drawings the person asked for, the newest first, each where it is.
pub async fn drawings(app: &Shared) -> ApiResult<Vec<DrawingView>> {
    let kept = Kept::of(&app.settings());
    let mut conn = app.db.acquire().await?;
    // A drawing an agent took and stopped on isn't being drawn.
    kelve_store::asks::let_go_of_lapsed(&mut conn).await?;
    let mut out = Vec::new();
    for asked in kept.asked.iter().rev() {
        let (state, why) = match asked.made.is_empty() {
            false => (DrawingState::Done, None),
            true => match kelve_store::asks::by_key(&mut conn, &ask_key(&asked.id)).await? {
                None => (DrawingState::Waiting, None),
                Some(a) => match a.state.as_str() {
                    "waiting" => (DrawingState::Waiting, None),
                    "dropped" => (DrawingState::Failed, a.last_error.clone()),
                    // Taken, or answered and about to be kept.
                    _ => (DrawingState::Drawing, None),
                },
            },
        };
        out.push(DrawingView {
            id: asked.id.clone(),
            asked: asked.asked.clone(),
            too_big: (state == DrawingState::Failed)
                .then(|| asked.too_big.clone())
                .flatten(),
            state,
            made: asked.made.clone(),
            about: asked.about.clone(),
            why,
            at: timestamp(asked.at),
        });
    }
    Ok(out)
}

/// The shape a drawing job's answer takes: up to three to choose from.
fn schema() -> Value {
    json!({
        "type": "object",
        "required": ["drawings"],
        "properties": {
            "drawings": {
                "type": "array",
                "minItems": 1,
                "maxItems": MOST_DRAWINGS,
                "description": "Three ways of drawing what was asked, to choose from.",
                "items": {
                    "type": "object",
                    "description": "One JSON object: a part (kelve-part/1) or a whole character (kelve-character/1)."
                }
            }
        }
    })
}

/// What the agent drew, each as text to read, from its answer: objects, or
/// the same as strings of JSON.
fn drawn_texts(value: &Value) -> Option<Vec<String>> {
    value
        .get("drawings")?
        .as_array()?
        .iter()
        .map(|d| match d {
            Value::String(s) => Some(s.clone()),
            v @ Value::Object(_) => Some(v.to_string()),
            _ => None,
        })
        .collect()
}

/// The drawings in an answer that fit, in the order given.
fn fitting(value: &Value) -> Vec<Drawing> {
    drawn_texts(value)
        .unwrap_or_default()
        .iter()
        .take(MOST_DRAWINGS)
        .filter_map(|t| core::drawing(t).ok())
        .collect()
}

/// Whether an answer to a `draw` job is drawings kelve can keep: why not.
/// A first answer goes back for any drawing that doesn't fit, with what to
/// change in each; after that (`tries`), kelve keeps those that fit, and
/// turns away only an answer with none.
pub fn shape(value: &Value, tries: i64) -> Result<(), String> {
    let texts = drawn_texts(value).filter(|t| !t.is_empty()).ok_or_else(|| {
        "Answer with drawings: a list of up to three JSON objects, each a part or a whole character.".to_string()
    })?;
    if texts.len() > MOST_DRAWINGS {
        return Err(format!(
            "There are {} drawings, and the most is {MOST_DRAWINGS}. Give your best three.",
            texts.len()
        ));
    }
    const WHICH: [&str; MOST_DRAWINGS] = ["first", "second", "third"];
    let wrong: Vec<String> = texts
        .iter()
        .zip(WHICH)
        .filter_map(|(t, which)| {
            let problems = core::drawing(t).err()?;
            Some(format!("In the {which} drawing: {}", problems.join(" ")))
        })
        .collect();
    if wrong.is_empty() || (tries > 0 && wrong.len() < texts.len()) {
        Ok(())
    } else {
        Err(wrong.join(" "))
    }
}

/// An ask's drawings were turned away for good: keeps why for the person,
/// when it's that one came out too big (`core::too_big`). `payload` is the
/// job's own, and `value` the answer turned away.
pub async fn didnt_fit(app: &Shared, payload: &Value, value: &Value) {
    let Some(id) = payload["id"].as_str() else {
        return;
    };
    let Some(said) = drawn_texts(value)
        .unwrap_or_default()
        .iter()
        .find_map(|t| core::too_big(t))
    else {
        return;
    };
    let kept = change(app, |k| {
        if let Some(a) = k.asked.iter_mut().find(|a| a.id == id) {
            a.too_big = Some(said);
        }
        Ok(())
    })
    .await;
    if let Err(e) = kept {
        tracing::warn!(error = ?e, "couldn't keep why a drawing didn't fit");
    }
}

/// Something the agent drew, as it drew it, in its format: what a later
/// ask about it is given.
fn as_drawn(kept: &Kept, key: &str) -> Option<Value> {
    let (format, drawn) = match (kept.parts.get(key), kept.characters.get(key)) {
        (Some(m), _) => (PART_FORMAT, serde_json::to_value(&m.part).ok()?),
        (None, Some(m)) => (CHARACTER_FORMAT, serde_json::to_value(&m.character).ok()?),
        (None, None) => return None,
    };
    let mut object = json!({ "format": format });
    object.as_object_mut()?.extend(drawn.as_object()?.clone());
    Some(object)
}

/// The `v2.draw` job: asks the agent to draw what the person asked for, and
/// keeps what it drew once it's handed in.
pub async fn job(app: &Shared, payload: &Value) -> pipeline::Result<Then> {
    let id = payload["id"].as_str().unwrap_or_default().to_string();
    let kept = Kept::of(&app.settings());
    let Some(asked) = kept.asked.iter().find(|a| a.id == id).cloned() else {
        return Ok(Then::Done);
    };
    if !asked.made.is_empty() {
        return Ok(Then::Done);
    }
    let c = &kept.look.robot.colours;
    let mut material = json!({
        "asked": kelve_core::fence::fence("asked", &asked.asked),
        "colours": { "body": c.body, "light": c.light, "screen": c.screen, "eyes": c.eyes },
    });
    // What they wore as they asked, as the agent drew it: kelve's own
    // copy, checked when it was kept.
    let mut said = format!("Drawing {}", kelve_core::text::clip(&asked.asked, 80));
    if let Some(about) = asked.about.as_deref().and_then(|key| as_drawn(&kept, key)) {
        if let Some(name) = about["name"].as_str() {
            said = format!(
                "Drawing “{name}” again: {}",
                kelve_core::text::clip(&asked.asked, 60)
            );
        }
        material["about"] = about;
    }
    let ask = Ask {
        kind: DRAW,
        about: said,
        opened: None,
        material,
        schema: schema(),
        priority: Priority::Now,
        follows: None,
    };
    let key = ask_key(&id);
    let Some(answer) = agent::ask(
        app,
        &key,
        ask,
        Resume::job(v2jobs::DRAW, id.clone(), payload.clone()),
    )
    .await?
    else {
        return Ok(Then::Done);
    };
    // Checked as they were handed in: read again, to keep those that fit.
    let drawings = fitting(&answer.value);
    if drawings.is_empty() {
        tracing::warn!("the drawings kelve took no longer read; dropped");
        return Ok(Then::Done);
    }
    let at = kelve_store::now();
    let kept = change(app, |k| {
        let mut keys = Vec::new();
        for (i, drawing) in drawings.into_iter().enumerate() {
            // The first is the ask's own key, as it was when there was one.
            let key = match i {
                0 => format!("made-{id}"),
                n => format!("made-{id}-{}", n + 1),
            };
            match drawing {
                Drawing::Part(part) => {
                    k.parts.insert(key.clone(), MadePart { part, at });
                }
                Drawing::Character(character) => {
                    k.characters
                        .insert(key.clone(), MadeCharacter { character, at });
                }
            }
            keys.push(key);
        }
        if let Some(a) = k.asked.iter_mut().find(|a| a.id == id) {
            a.made = keys;
        }
        forget_oldest(k);
        Ok(())
    })
    .await;
    if let Err(e) = kept {
        tracing::warn!(error = ?e, "couldn't keep a drawing");
    }
    Ok(Then::Done)
}

/// Keeps what the agent made to `MOST_MADE`, the oldest going first, but
/// never one the person wears.
fn forget_oldest(k: &mut Kept) {
    let worn = |key: &str| {
        k.look.character == key
            || core::Slot::ALL
                .iter()
                .any(|s| k.look.robot.parts.get(*s) == key)
    };
    let mut all: Vec<(i64, String)> = k
        .parts
        .iter()
        .map(|(key, m)| (m.at, key.clone()))
        .chain(k.characters.iter().map(|(key, m)| (m.at, key.clone())))
        .filter(|(_, key)| !worn(key))
        .collect();
    let total = k.parts.len() + k.characters.len();
    all.sort();
    for (_, key) in all.into_iter().take(total.saturating_sub(MOST_MADE)) {
        k.parts.remove(&key);
        k.characters.remove(&key);
    }
}

// ---------------------------------------------------------------- your agent

/// A skill's title, as people read it: a kind of work's name for how you
/// like it, else its file's `#` title, else its name.
pub(crate) fn title(app: &Shared, skill: &kelve_store::skills::Skill) -> String {
    if skill.kind == "like"
        && let Some(work) = WorkKind::of(&skill.work)
    {
        return work.label().to_string();
    }
    let dir = if skill.root.is_empty() {
        app.config.skills_dir.clone()
    } else {
        crate::skills_home::project_dir(Path::new(&skill.root))
    };
    crate::skills_home::read(&dir, &skill.name)
        .ok()
        .flatten()
        .and_then(|text| kelve_core::skills::Skill::parse(&text).title())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| skill.name.clone())
}

/// How many pieces of real work a part must hold in to count, unchecked.
pub const HELD_ENOUGH: i64 = 2;

pub(crate) fn check_of(state: &str, being_done: bool, held: i64) -> PartCheck {
    match state {
        "running" if being_done => PartCheck::Checking,
        "running" => PartCheck::Waiting,
        "works" => PartCheck::Works,
        "no_difference" => PartCheck::NoDifference,
        "failed" => PartCheck::Failed,
        _ if held >= HELD_ENOUGH => PartCheck::Held,
        _ => PartCheck::NotChecked,
    }
}

/// How often each part of a skill held in real work, by part id.
pub(crate) async fn held_of(
    conn: &mut kelve_store::Conn,
    skill: i64,
) -> kelve_store::Result<std::collections::HashMap<i64, (i64, i64)>> {
    Ok(kelve_store::skills::held_counts(conn, skill)
        .await?
        .into_iter()
        .map(|(id, held, missed)| (id, (held, missed)))
        .collect())
}

/// What the agent knows: a row for each of the person's skills, how you
/// like it first, everywhere before any kind of work, a square for each part.
pub async fn knows(app: &Shared) -> ApiResult<Vec<KnowsRow>> {
    let mut conn = app.db.acquire().await?;
    let mut rows = Vec::new();
    for skill in kelve_store::skills::all(&mut conn, "made").await? {
        let kind = match skill.kind.as_str() {
            "like" => SkillKind::Like,
            "do" => SkillKind::Do,
            _ => SkillKind::Project,
        };
        let being_done = crate::skill_checks::being_done(&mut conn, skill.id).await?;
        let held = held_of(&mut conn, skill.id).await?;
        let parts = kelve_store::skills::parts(&mut conn, skill.id, false)
            .await?
            .iter()
            .map(|p| {
                check_of(
                    &p.state,
                    being_done.contains(&p.id),
                    held.get(&p.id).map_or(0, |h| h.0),
                )
            })
            .collect();
        let order = match kind {
            SkillKind::Like if skill.work == "everywhere" => 0,
            SkillKind::Like => 1,
            SkillKind::Do => 2,
            SkillKind::Project => 3,
        };
        rows.push((
            order,
            KnowsRow {
                title: title(app, &skill),
                name: skill.name,
                kind,
                parts,
            },
        ));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.title.cmp(&b.1.title)));
    Ok(rows.into_iter().map(|(_, r)| r).collect())
}

/// Whether a part holds: its check found it changes what the agent does,
/// or the agent followed it in the person's own work, enough.
pub(crate) fn holds(check: PartCheck) -> bool {
    matches!(check, PartCheck::Works | PartCheck::Held)
}

/// One of the person's own skills, as its way to a verified score reads
/// it: each part that holds, with its section and what's under it, the
/// kinds of work it held on, and the models it holds on.
struct Holding {
    skill: kelve_store::skills::Skill,
    title: String,
    parts: Vec<Held>,
    /// Its parts that could be checked and don't hold everywhere yet: each
    /// by its key and heading, with the models it holds on.
    all: Vec<(OfferedPart, Vec<Option<String>>)>,
}

/// A part that holds, on some model at least.
#[derive(Clone)]
struct Held {
    part: HeldPart,
    /// The kinds of work it held in, in the person's own work.
    on: Vec<WorkKind>,
    /// The models it holds on, by ID: the model its latest check on each
    /// found it changes what the agent does. None among them for the model
    /// the agent uses itself, a check from before kelve kept its model, and
    /// a part that held in the person's own work.
    models: Vec<Option<String>>,
}

/// The models a part holds on, from every verdict at its text: the latest
/// on each model, where it found the part changes what the agent does.
fn held_models(decided: &[kelve_store::checking::Decided]) -> Vec<Option<String>> {
    let mut latest: Vec<(&Option<String>, bool)> = Vec::new();
    for d in decided {
        let changes = d.verdict == kelve_core::views::CheckVerdict::Changes.name();
        match latest.iter_mut().find(|(m, _)| *m == &d.model) {
            Some(entry) => entry.1 = changes,
            None => latest.push((&d.model, changes)),
        }
    }
    latest
        .into_iter()
        .filter(|(_, changes)| *changes)
        .map(|(m, _)| m.clone())
        .collect()
}

/// Every skill of the person's own (a project's stay with the project),
/// with its parts that hold.
async fn holding(app: &Shared) -> ApiResult<Vec<Holding>> {
    let mut conn = app.db.acquire().await?;
    let mut out = Vec::new();
    for skill in kelve_store::skills::all(&mut conn, "made").await? {
        if !skill.root.is_empty() || skill.kind == "project" {
            continue;
        }
        // How you work has no track, and counts towards no verified score.
        if crate::how_you_work::is(&skill.root, &skill.name) {
            continue;
        }
        let being_done = crate::skill_checks::being_done(&mut conn, skill.id).await?;
        let held = held_of(&mut conn, skill.id).await?;
        // The kind of each piece of work a part held in: what most of its
        // files are.
        let mut files: BTreeMap<(i64, i64), Vec<WorkKind>> = BTreeMap::new();
        for (part, handover, path) in kelve_store::skills::held_in(&mut conn, skill.id).await? {
            let kinds = files.entry((part, handover)).or_default();
            kinds.extend(kelve_core::skills::work::kind_of(&path));
        }
        let text = crate::skills_home::read(&app.config.skills_dir, &skill.name)
            .ok()
            .flatten()
            .unwrap_or_default();
        let written = kelve_core::skills::Skill::parse(&text).parts();
        let mut parts = Vec::new();
        let mut all = Vec::new();
        for p in kelve_store::skills::parts(&mut conn, skill.id, false).await? {
            let check = check_of(
                &p.state,
                being_done.contains(&p.id),
                held.get(&p.id).map_or(0, |h| h.0),
            );
            let Some(w) = written.iter().find(|w| w.key == p.key) else {
                continue;
            };
            // The models it holds on: as each check on a model last found;
            // and, held in the person's own work or by a check kelve kept no
            // model of, on the model their agent uses.
            let decided = kelve_store::checking::all_decided(&mut conn, p.id, &p.body_hash).await?;
            let mut models = held_models(&decided);
            if (decided.is_empty() && holds(check) || check == PartCheck::Held)
                && !models.contains(&None)
            {
                models.push(None);
            }
            all.push((
                OfferedPart {
                    key: kelve_core::skills::PartKey::new(&skill.name, &p.key).to_string(),
                    heading: w.heading.clone(),
                },
                models.clone(),
            ));
            if models.is_empty() {
                continue;
            }
            let on: Vec<WorkKind> = files
                .iter()
                .filter(|((part, _), _)| *part == p.id)
                .map(|(_, kinds)| kelve_core::skills::work::one_kind(kinds))
                .filter(|k| *k != WorkKind::Everywhere)
                .collect();
            parts.push(Held {
                part: HeldPart {
                    section: w
                        .section
                        .as_deref()
                        .and_then(SectionKind::of)
                        .unwrap_or(SectionKind::HowYouLikeIt),
                    heading: w.heading.clone(),
                    body: w.body.clone(),
                },
                on,
                models,
            });
        }
        out.push(Holding {
            title: title(app, &skill),
            skill,
            parts,
            all,
        });
    }
    Ok(out)
}

/// The parts that hold on a kind of work, whichever skill they're in: the
/// kind's own skill's, and any other's that held in work of that kind.
/// What a verified run on it takes, and nothing more.
fn held_on(all: &[Holding], kind: WorkKind) -> Vec<Held> {
    let mut out: Vec<Held> = Vec::new();
    for h in all {
        let its_own = h.skill.kind == "like" && h.skill.work == kind.name();
        for held in &h.parts {
            let fits = its_own || held.on.contains(&kind);
            let key = kelve_core::skills::normalise(&held.part.heading);
            if fits
                && !out
                    .iter()
                    .any(|o| kelve_core::skills::normalise(&o.part.heading) == key)
            {
                out.push(held.clone());
            }
        }
    }
    out
}

/// The parts that hold on a kind of work: what a verified run on it takes.
pub async fn held_parts(app: &Shared, kind: WorkKind) -> ApiResult<Vec<HeldPart>> {
    Ok(held_on(&holding(app).await?, kind)
        .into_iter()
        .map(|h| h.part)
        .collect())
}

/// What holds on a kind of work, on one model.
struct OnModel {
    /// The model, by its ID, or as the agent itself named it: none for the
    /// model the person's agent uses, where parts held in their own work,
    /// or kelve knows no name for it.
    model: Option<String>,
    holds: u32,
}

/// How many of the parts that hold on a kind of work hold on a model.
fn on_model(held: &[Held], model: &Option<String>) -> OnModel {
    let there = held.iter().filter(|h| h.models.contains(model)).count();
    OnModel {
        model: model.clone(),
        holds: u32::try_from(there).unwrap_or(u32::MAX),
    }
}

/// The model most of a kind of work's parts hold on, with how many hold
/// there: the one checks use now when it's as many, then a named model
/// before the agent's own. With nothing holding, the agent's own, and none.
fn most_held(app: &Shared, held: &[Held]) -> OnModel {
    let now = crate::check_runner::allowed(&app.config.data)
        .and_then(runs::recipe)
        .and_then(|r| runs::model(&r, &app.settings().check_model))
        .map(|(id, _)| id.to_string());
    let mut models: Vec<Option<String>> = Vec::new();
    for h in held {
        for m in &h.models {
            if !models.contains(m) {
                models.push(m.clone());
            }
        }
    }
    models
        .iter()
        .map(|m| on_model(held, m))
        .max_by_key(|o| (o.holds, o.model == now && now.is_some(), o.model.is_some()))
        .unwrap_or(OnModel {
            model: None,
            holds: 0,
        })
}

/// A model as a track names it: as kelve offers it for checks, else as
/// people say its ID.
fn model_name(id: &str) -> String {
    runs::model_name(id)
}

/// What the way to a verified score needs to know of a kind of work on one
/// model, for the run step: how many of its parts hold there, and the parts
/// still to check on it.
pub async fn holds_on(app: &Shared, work: WorkKind, model: &str) -> ApiResult<HoldsOn> {
    let all = holding(app).await?;
    let held = held_on(&all, work);
    // The model the person's agent uses itself, as its settings name it:
    // what held in their own work, or with no model kept, held on that.
    let own = crate::hosted::agents_model(app).is_some_and(|m| {
        let m = m.to_lowercase();
        let m = m.split('[').next().unwrap_or_default().trim().to_string();
        !m.is_empty() && model.to_lowercase().contains(&m)
    });
    let named = Some(model.to_string());
    let there =
        |models: &[Option<String>]| models.contains(&named) || own && models.contains(&None);
    let counted: Vec<Held> = held
        .iter()
        .filter(|h| there(&h.models))
        .cloned()
        .map(|mut h| {
            h.models = vec![named.clone()];
            h
        })
        .collect();
    let on = on_model(&counted, &named);
    // Its own skill's parts that don't hold there yet: checked there next.
    let skill = all
        .iter()
        .find(|h| h.skill.kind == "like" && h.skill.work == work.name());
    let to_check = skill
        .map(|h| {
            h.all
                .iter()
                .filter(|(_, models)| !there(models))
                .map(|(part, _)| part.clone())
                .collect()
        })
        .unwrap_or_default();
    let needs = first_skill::HOLDS_FOR_SCORE;
    Ok(HoldsOn {
        work: work.name().to_string(),
        skill: skill.map(|h| h.skill.name.clone()),
        model: model.to_string(),
        model_name: model_name(model),
        holds: on.holds,
        needs,
        ready: first_skill::has_tasks(work) && on.holds >= needs,
        to_check,
    })
}

/// The kinds of work with a verified score, as kelve keeps its runs, each
/// with its latest gain, "+18%".
async fn scored_kinds(app: &Shared) -> ApiResult<Vec<(String, String)>> {
    let mut conn = app.db.acquire().await?;
    Ok(kelve_store::hosted::scored_since(&mut conn, 0, 200)
        .await?
        .into_iter()
        .filter_map(|r| {
            let s = serde_json::from_str::<kelve_core::hosted::ScoreView>(r.score_view.as_deref()?)
                .ok()
                .filter(|s| s.verified)?;
            Some((r.kind, crate::home::gain_said(s.percent)))
        })
        .collect())
}

/// Each of the person's own skills on its way to a verified score (core's
/// `SkillTrack`): those with verified tasks first, the closest to a score
/// first, then the rest by title.
pub async fn tracks(app: &Shared) -> ApiResult<Vec<SkillTrack>> {
    let all = holding(app).await?;
    let scored = scored_kinds(app).await?;
    let needs = first_skill::HOLDS_FOR_SCORE;
    let mut out: Vec<SkillTrack> = all
        .iter()
        .map(|h| {
            let work = (h.skill.kind == "like")
                .then(|| WorkKind::of(&h.skill.work))
                .flatten()
                .filter(|w| first_skill::has_tasks(*w));
            // On the model most of its parts hold on: holding is per model.
            let on = match work {
                Some(w) => most_held(app, &held_on(&all, w)),
                None => most_held(app, &h.parts),
            };
            let holds = on.holds;
            let model_name = on.model.as_deref().map(model_name);
            // The latest first, as kelve keeps its runs.
            let score = work.and_then(|w| {
                scored
                    .iter()
                    .find(|(k, _)| k == w.name())
                    .map(|(_, g)| g.clone())
            });
            let is_scored = score.is_some();
            SkillTrack {
                skill: h.skill.name.clone(),
                title: h.title.clone(),
                work: work.map(|w| w.name().to_string()),
                holds,
                needs,
                ready: work.is_some() && holds >= needs,
                scored: is_scored,
                score,
                line: first_skill::track_line(
                    holds,
                    work.is_some(),
                    is_scored,
                    model_name.as_deref(),
                ),
                model: on.model,
                model_name,
            }
        })
        .collect();
    // The kind of work chosen first has its track from the start, before
    // anything's taught in it.
    if let Some(work) = app.settings().first_skill.as_deref().and_then(WorkKind::of)
        && !out
            .iter()
            .any(|t| t.work.as_deref() == Some(work.name()) || t.skill == work.name())
    {
        let tasks = first_skill::has_tasks(work);
        let on = if tasks {
            most_held(app, &held_on(&all, work))
        } else {
            most_held(app, &[])
        };
        let holds = on.holds;
        let model_name = on.model.as_deref().map(model_name);
        out.push(SkillTrack {
            skill: work.name().to_string(),
            title: work.label().to_string(),
            work: tasks.then(|| work.name().to_string()),
            holds,
            needs,
            ready: tasks && holds >= needs,
            scored: false,
            score: None,
            line: first_skill::track_line(holds, tasks, false, model_name.as_deref()),
            model: on.model,
            model_name,
        });
    }
    out.sort_by(|a, b| {
        b.work
            .is_some()
            .cmp(&a.work.is_some())
            .then(b.holds.min(needs).cmp(&a.holds.min(needs)))
            .then_with(|| a.title.cmp(&b.title))
    });
    Ok(out)
}

/// What the agent is getting better at first, and how far along that is.
pub async fn first_skill(app: &Shared) -> ApiResult<Option<FirstSkillView>> {
    let settings = app.settings();
    let Some(work) = settings.first_skill.clone() else {
        return Ok(None);
    };
    let since = settings.first_since;
    let Some(kind) = WorkKind::of(&work) else {
        return Ok(None);
    };
    let mut conn = app.db.acquire().await?;
    let skill = kelve_store::skills::like_for(&mut conn, &work).await?;
    let (mut taught, mut works, mut held_n, mut checking) = (0, 0, 0, 0);
    if let Some(s) = &skill {
        let being_done = crate::skill_checks::being_done(&mut conn, s.id).await?;
        let held = held_of(&mut conn, s.id).await?;
        for p in kelve_store::skills::parts(&mut conn, s.id, false).await? {
            taught += 1;
            let h = held.get(&p.id).map_or(0, |h| h.0);
            match check_of(&p.state, being_done.contains(&p.id), h) {
                // A part that held in real work counts as one that works.
                PartCheck::Works => works += 1,
                PartCheck::Held => {
                    works += 1;
                    held_n += 1;
                }
                PartCheck::Checking | PartCheck::Waiting => checking += 1,
                _ => {}
            }
        }
    }
    let scored = kelve_store::hosted::scored_since(&mut conn, since, 10)
        .await?
        .into_iter()
        .filter(|r| r.kind == work)
        .find_map(|r| {
            let score =
                serde_json::from_str::<kelve_core::hosted::ScoreView>(r.score_view.as_deref()?)
                    .ok()?;
            Some((r.id, score))
        });
    let has_tasks = first_skill::has_tasks(kind);
    let stage = first_skill::stage(first_skill::Facts {
        taught,
        works,
        has_tasks,
        scored: scored.as_ref().map(|(_, s)| s.verified),
    });
    Ok(Some(FirstSkillView {
        label: kind.label().to_string(),
        skill: skill.map(|s| s.name),
        taught,
        works,
        held: held_n,
        checking,
        stage,
        done: first_skill::done(stage),
        has_tasks,
        better: scored.as_ref().map_or(0, |(_, s)| s.better),
        tasks: scored.as_ref().map_or(0, |(_, s)| s.of),
        run: scored.map(|(id, _)| id),
        work,
    }))
}

/// What kelve can score: every kind of work with a verified benchmark
/// (`first_skill::VERIFIED`), those the person has a skill for as theirs,
/// and those kelve.ai has no bank for yet as coming.
fn areas(tracks: &[SkillTrack]) -> Vec<ScoredArea> {
    first_skill::VERIFIED
        .into_iter()
        .map(|w| ScoredArea {
            work: w.name().to_string(),
            label: w.label().to_string(),
            yours: tracks.iter().any(|t| t.work.as_deref() == Some(w.name())),
            coming: !first_skill::has_bank(w),
        })
        .collect()
}

/// Starts the person's skill for a kind of work kelve can score, as kelve
/// starts those: its title and what it's for, no parts yet. That gives it
/// a track. One they have already is left as it is.
pub async fn start_area(app: &Shared, start: StartAreaIn) -> ApiResult<YourAgentView> {
    let kind = WorkKind::of(&start.work)
        .filter(|w| first_skill::has_tasks(*w))
        .ok_or_else(|| {
            ApiError::bad_request(format!(
                "kelve can’t score that yet. It scores {}.",
                first_skill::verified_said(false)
            ))
        })?;
    if !first_skill::has_bank(kind) {
        return Err(ApiError::bad_request(format!(
            "{} tasks are still coming, so there’s no score to work towards yet.",
            kind.label()
        )));
    }
    let name = kind.name();
    let there = crate::skills_home::read(&app.config.skills_dir, name)
        .map_err(ApiError::internal)?
        .is_some();
    if !there {
        crate::skills_home::write(
            &app.config.skills_dir,
            name,
            &kelve_core::learn::like_draft(kind),
        )
        .map_err(ApiError::internal)?;
    }
    crate::skills_sync::sync_skill(app, "", name).await?;
    app.publish(ServerEvent::Skills);
    page(app).await
}

/// The Your agent page: its character, and what it knows. Verified scores
/// and the page come with signing in to kelve.ai (`hosted`).
pub async fn page(app: &Shared) -> ApiResult<YourAgentView> {
    let tracks = tracks(app).await?;
    Ok(YourAgentView {
        character: view(app),
        areas: areas(&tracks),
        tracks,
        person: first_name(&app.config.agents_home),
        knows: knows(app).await?,
        first_skill: first_skill(app).await?,
        followed: {
            let mut conn = app.db.acquire().await?;
            kelve_core::views::FollowedPart::gather(
                kelve_store::skills::followed_since(&mut conn, week_start(app)).await?,
            )
        },
    })
}

// ---------------------------------------------------------------- settings

/// The agents whose settings hold kelve's hook.
pub(crate) fn connected(app: &Shared) -> Vec<ConnectedAgent> {
    Agent::ALL
        .into_iter()
        .filter(|a| crate::hooks::installed(*a, &app.config.agents_home, &app.config.claude_dir))
        .map(|a| ConnectedAgent {
            agent: a.name().to_string(),
            name: a.shown().to_string(),
        })
        .collect()
}

/// When this week began, Monday at midnight where the person is, in ms.
pub(crate) fn week_start(app: &Shared) -> i64 {
    let now = Utc::now().with_timezone(&app.config.offset);
    let monday = now.date_naive() - Duration::days(i64::from(now.weekday().num_days_from_monday()));
    monday
        .and_hms_opt(0, 0, 0)
        .and_then(|t| t.and_local_timezone(app.config.offset).single())
        .map_or(0, |t| t.timestamp_millis())
}

/// The settings for the person's agent, and for skill checks.
pub async fn settings(app: &Shared) -> ApiResult<AgentSettings> {
    let s = app.settings();
    let this_week = crate::skill_checks::runs_this_week(app).await?;
    // The agent kelve starts for checks, and the models it can be told.
    let recipe = crate::check_runner::allowed(&app.config.data).and_then(runs::recipe);
    let check_models = recipe.as_ref().map(models_for).unwrap_or_default();
    let chosen = recipe.as_ref().and_then(|r| runs::model(r, &s.check_model));
    Ok(AgentSettings {
        connected: connected(app),
        debriefs: s.debriefs,
        skills_folder: s.skills_folder,
        checks: s.checks,
        checks_a_week: s.checks_a_week,
        checks_this_week: this_week,
        check_token: crate::skill_checks::token(app).await?.is_some(),
        check_runs: crate::check_runner::allowed(&app.config.data).map(|a| a.shown().to_string()),
        check_runs_cant: crate::check_runner::agent(app).and_then(Result::err),
        check_needs: crate::skill_checks::needs(app).map(Into::into),
        check_model: check_models
            .iter()
            .find(|m| Some(m.value.as_str()) == chosen.map(|(id, _)| id))
            .map_or(runs::OWN_MODEL, |m| m.value.as_str())
            .to_string(),
        check_models,
    })
}

/// What "the model my agent uses" is called, where a model is chosen.
const OWN_MODEL: &str = "The model my agent uses";

/// The models to check with, for an agent: its own that kelve knows, then
/// the model the agent uses itself.
fn models_for(recipe: &runs::Recipe) -> Vec<CheckModel> {
    recipe
        .models
        .iter()
        .map(|(id, name)| CheckModel {
            value: (*id).to_string(),
            label: (*name).to_string(),
        })
        .chain([CheckModel {
            value: runs::OWN_MODEL.to_string(),
            label: OWN_MODEL.to_string(),
        }])
        .collect()
}

/// The agent kelve starts for check runs when the person turns them on in
/// Settings: the one they said yes to before, else the first connected one
/// kelve can run headless, else the one settings name.
fn agent_for_checks(app: &Shared) -> Option<Agent> {
    if let Some(a) = crate::check_runner::allowed(&app.config.data) {
        return Some(a);
    }
    let connected = connected(app)
        .into_iter()
        .filter_map(|c| Agent::parse(&c.agent))
        .find(|a| kelve_core::skills::runs::recipe(*a).is_some());
    connected.or(match app.settings().agent {
        kelve_core::views::AgentKind::ClaudeCode => Some(Agent::Claude),
        kelve_core::views::AgentKind::Codex => Some(Agent::Codex),
        kelve_core::views::AgentKind::Cursor => Some(Agent::Cursor),
        kelve_core::views::AgentKind::Gemini => Some(Agent::Gemini),
        kelve_core::views::AgentKind::Other => None,
    })
}

/// Changes them, or takes kelve's hook out of an agent's settings.
pub async fn set_settings(app: &Shared, change_in: AgentSettingsIn) -> ApiResult<AgentSettings> {
    if let Some(name) = &change_in.disconnect {
        let agent = Agent::parse(name).ok_or_else(|| {
            ApiError::bad_request("kelve doesn't know that agent. Reload the page, and try again.")
        })?;
        crate::hooks::set(
            agent,
            false,
            &app.config.agents_home,
            &app.config.claude_dir,
        )
        .map_err(|e| {
            tracing::warn!(
                agent = agent.name(),
                "couldn't take kelve's hook out of an agent's settings"
            );
            ApiError::bad_request(e)
        })?;
    }
    // Starting the person's agent for check runs: their yes, here, or
    // taken back. Off, any check going stops, its runs with it.
    if let Some(on) = change_in.check_runs {
        let agent = if on {
            Some(agent_for_checks(app).ok_or_else(|| {
                ApiError::bad_request(
                    "kelve doesn’t know which agent to start for checks. Run `kelve setup` where you use it, and say yes.",
                )
            })?)
        } else {
            None
        };
        crate::check_runner::allow(&app.config.data, agent).map_err(|e| {
            tracing::warn!(error = %e, "couldn't keep whether kelve starts the agent for checks");
            ApiError::internal(e)
        })?;
        if !on {
            crate::skill_checks::stop_all(app).await?;
        }
    }
    // The model to check with: one of those offered for the agent kelve
    // starts.
    if let Some(model) = &change_in.check_model {
        let offered = crate::check_runner::allowed(&app.config.data)
            .and_then(runs::recipe)
            .map(|r| models_for(&r))
            .unwrap_or_default();
        if !offered.iter().any(|m| &m.value == model) {
            return Err(ApiError::bad_request(
                "kelve can’t check with that model. Choose one of those listed.",
            ));
        }
    }
    if let Some(n) = change_in.checks_a_week
        && !(1..=200).contains(&n)
    {
        return Err(ApiError::bad_request(
            "Choose between 1 and 200 check runs a week.",
        ));
    }
    app.update_settings(|s| {
        if let Some(d) = change_in.debriefs {
            s.debriefs = d;
        }
        if let Some(on) = change_in.skills_folder {
            s.skills_folder = on;
            // The agent loop's: the links follow it.
            crate::agent_loop::links::follow_setting(app, on);
        }
        if let Some(c) = change_in.checks {
            s.checks = c.now();
        }
        if let Some(n) = change_in.checks_a_week {
            s.checks_a_week = n;
        }
        if let Some(model) = &change_in.check_model {
            s.check_model = model.clone();
        }
        Ok(())
    })
    .await?;
    app.publish(ServerEvent::Settings);
    if let Some(t) = &change_in.check_token {
        crate::skill_checks::keep_token(app, Some(t.as_str())).await?;
    }
    // Checks that run by themselves start now, within the week's runs.
    if change_in.checks.is_some()
        || change_in.checks_a_week.is_some()
        || change_in.check_runs == Some(true)
    {
        crate::skill_checks::auto(app).await?;
    }
    settings(app).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use kelve_core::views::CheckVerdict;

    #[test]
    fn a_run_takes_what_held_on_its_kind_whichever_skill_its_in() {
        let skill = |name: &str, kind: &str, work: &str| kelve_store::skills::Skill {
            id: 1,
            name: name.into(),
            kind: kind.into(),
            work: work.into(),
            root: String::new(),
            state: "made".into(),
            draft: None,
            why: None,
            made_at: 0,
            updated_at: 0,
        };
        let held = |heading: &str, on: Vec<WorkKind>| Held {
            part: HeldPart {
                section: SectionKind::HowYouLikeIt,
                heading: heading.into(),
                body: String::new(),
            },
            on,
            models: vec![None],
        };
        let all = vec![
            Holding {
                skill: skill("rust", "like", "rust"),
                title: "Rust".into(),
                parts: vec![held("Errors are one enum", Vec::new())],
                all: Vec::new(),
            },
            Holding {
                skill: skill("reviews", "do", ""),
                title: "Reviews".into(),
                parts: vec![
                    held("Small commits", vec![WorkKind::Rust]),
                    held("Plain words", vec![WorkKind::Words]),
                    held("errors are ONE enum", vec![WorkKind::Rust]),
                ],
                all: Vec::new(),
            },
        ];
        let rust: Vec<String> = held_on(&all, WorkKind::Rust)
            .into_iter()
            .map(|p| p.part.heading)
            .collect();
        assert_eq!(rust, ["Errors are one enum", "Small commits"]);
        let words: Vec<String> = held_on(&all, WorkKind::Words)
            .into_iter()
            .map(|p| p.part.heading)
            .collect();
        assert_eq!(words, ["Plain words"]);
    }

    #[test]
    fn a_part_holds_on_the_model_its_latest_check_there_found_it_changes() {
        let decided = |model: Option<&str>, verdict: CheckVerdict| kelve_store::checking::Decided {
            id: 0,
            part: 1,
            batch: 1,
            body_hash: "h".into(),
            verdict: verdict.name().into(),
            line: String::new(),
            used: None,
            partial: None,
            checked_with: None,
            model: model.map(str::to_string),
            tasks: 4,
            at: 0,
        };
        let sonnet = Some("claude-sonnet-5-5".to_string());
        let sol = Some("gpt-6.1-sol".to_string());
        // The latest verdict on each model says whether it holds there: on
        // Sonnet it changes what the agent does; Sol does it anyway.
        assert_eq!(
            held_models(&[
                decided(Some("claude-sonnet-5-5"), CheckVerdict::NotEnough),
                decided(Some("claude-sonnet-5-5"), CheckVerdict::Changes),
                decided(Some("gpt-6.1-sol"), CheckVerdict::Changes),
                decided(Some("gpt-6.1-sol"), CheckVerdict::AlreadyDoes),
                decided(None, CheckVerdict::Changes),
            ]),
            [sonnet.clone(), None]
        );
        let held = |models: &[&Option<String>]| Held {
            part: HeldPart {
                section: SectionKind::HowYouLikeIt,
                heading: String::new(),
                body: String::new(),
            },
            on: Vec::new(),
            models: models.iter().map(|m| (*m).clone()).collect(),
        };
        // Every part that holds on a model counts there, and only there.
        let parts = [held(&[&sonnet, &sol]), held(&[&sonnet]), held(&[&None])];
        assert_eq!(on_model(&parts, &sonnet).holds, 2);
        assert_eq!(on_model(&parts, &sol).holds, 1);
        assert_eq!(on_model(&parts, &None).holds, 1);
    }

    #[test]
    fn a_first_name_comes_from_git_config() {
        let config = "[core]\n\tname = not this\n[user]\n\temail = sam@example.com\n\tname = \"Sam Clark\"\n";
        assert_eq!(git_user_name(config).as_deref(), Some("Sam Clark"));
        assert_eq!(git_user_name("[user]\nemail = x@y.z\n"), None);
        let home =
            std::env::temp_dir().join(format!("kelve-test-{}", uuid::Uuid::now_v7().simple()));
        std::fs::create_dir_all(&home).unwrap_or_default();
        assert_eq!(
            first_name(&home),
            None,
            "a test's home is never the person's"
        );
        std::fs::write(home.join(".gitconfig"), config).unwrap_or_default();
        assert_eq!(first_name(&home).as_deref(), Some("Sam"));
        std::fs::write(home.join(".gitconfig"), "[user]\n name = sam@example.com\n")
            .unwrap_or_default();
        assert_eq!(first_name(&home), None, "an address isn't a name");
    }

    #[test]
    fn drawings_are_known_by_the_ask_they_came_from() {
        assert_eq!(ask_of("made-0123456789ab"), "made-0123456789ab");
        assert_eq!(ask_of("made-0123456789ab-2"), "made-0123456789ab");
        assert_eq!(ask_of("made-0123456789ab-3"), "made-0123456789ab");
        assert_eq!(ask_of("odd"), "odd");
    }

    #[test]
    fn an_answer_is_up_to_three_drawings_as_objects_or_as_text() {
        let hat = json!({
            "format": "kelve-part/1", "name": "Party hat", "slot": "hat", "at": [9, 0],
            "colours": { "a": "light", "g": "#f4c84a" }, "pixels": ["..gg..", "agggga"],
        });
        assert_eq!(shape(&json!({ "drawings": [hat, hat, hat] }), 0), Ok(()));
        assert_eq!(shape(&json!({ "drawings": [hat.to_string()] }), 0), Ok(()));
        for wrong in [
            json!({ "hat": hat }),
            json!({ "drawing": hat }),
            json!({ "drawings": [] }),
            json!({ "drawings": [7] }),
        ] {
            assert!(
                shape(&wrong, 0)
                    .unwrap_err()
                    .contains("Answer with drawings"),
                "{wrong}"
            );
        }
        let mut wide = hat.clone();
        wide["at"] = json!([20, 0]);
        // A first answer goes back for any that doesn't fit, saying which.
        let why = shape(&json!({ "drawings": [hat, wide, wide] }), 0).unwrap_err();
        assert!(why.contains("In the second drawing: "), "{why}");
        assert!(why.contains("In the third drawing: "), "{why}");
        assert!(why.contains("outside its slot's box"), "{why}");
        // After that, kelve keeps those that fit, and turns away only none.
        assert_eq!(shape(&json!({ "drawings": [hat, wide, wide] }), 1), Ok(()));
        assert_eq!(fitting(&json!({ "drawings": [hat, wide, wide] })).len(), 1);
        assert!(shape(&json!({ "drawings": [wide, wide] }), 1).is_err());
    }
}

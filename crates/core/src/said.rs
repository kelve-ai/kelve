//! What the person says to their agent as it works: whether a message
//! corrects it, read from its words alone, so a correction that says one of
//! their rules again counts against that rule (`persona::said_again`).

use std::sync::LazyLock;

use regex::Regex;

use crate::text::re;

/// The longest message read for a correction, in characters: a long one is
/// a request, not a correction.
pub const MOST_CORRECTION: usize = 600;

/// Words a message can open with that say nothing yet: "ok", "also", "and
/// then".
static FILLER: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        ^\s*(?:(?:ok(?:ay)?|right|great|thanks|cool|nice|also|and|so|then|now|hey|hi|yes|yeah|sure|alright)\b[\s,.!:;-]*)+
        ")
});

/// Words that open a correction: at the start of the message, they say no
/// to what was just done.
static OPENS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        ^\s*(?:no|nope|not\s+(?:like\s+)?that|wrong|stop|undo|revert|actually|wait|hmm|instead|rather|don'?t|do\s+not|never|we\s+use|i\s+said)\b
        ")
});

/// The openings among those that say no outright, whatever follows: unlike
/// "actually" or "wait", which can open a new question as well.
static SAYS_NO: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        ^\s*(?:no|nope|not\s+(?:like\s+)?that|wrong|stop|undo|revert|don'?t|do\s+not|never|i\s+said)\b
        ")
});

/// "No, not that", wherever it falls: what was just done, said to be wrong,
/// or one thing set against another.
static NOT_THAT: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b(?:not\s+(?:like\s+)?(?:that|this)|put\s+it\s+back|undo|revert|why\s+did\s+you|i\s+said|that'?s\s+(?:not|wrong)|isn'?t\s+(?:how|what)|wrong)\b
        | ,\s*not\b
        | \bnot\s+\w+,\s*but\b
        ")
});

/// A message that asks for something new, wherever it says so: a question
/// about what to do ("How can we…", "Could you…", "What if…"), or a
/// request ("We need…", "Let's…", "Add…").
static ASKS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \bhow\s+(?:can|could|do|would|should|might|shall)\s+(?:we|you|i)\b
        | \b(?:can|could|would|will)\s+you\b
        | \b(?:can|could|shall|should)\s+we\b
        | \bwhat\s+(?:if|about)\b
        | \bis\s+there\s+(?:a|any)\b
        | \bwhy\s+don'?t\s+we\b
        | \b(?:we|i)\s+(?:need|want|would\s+like)\s+(?:to|a|an|the|it)\b
        | \bi'?d\s+(?:like|love)\b
        | \blet'?s\b | \blet\s+us\b
        | \bwould\s+be\s+(?:a\s+)?(?:better|good|nice|great|best)\b
        | ^\s*(?:please\s+)?(?:add|build|create|implement|write|plan|design|research|look\s+into|find\s+out)\b
        | ^\s*(?:do|does|did|is|are|was|were|has|have|can|could|should|would|will|what|why|how|when|where|which|who)\b
        ")
});

/// Words that say a rule, wherever they fall: a correction when the message
/// also points at what was just done, and otherwise a request ("Always
/// show the date").
static RULES: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b(?:don'?t|do\s+not|never|always|should(?:n'?t)?|prefer|we\s+use|instead\s+of|rather\s+than|use\s+\S+\s+(?:here|instead))\b
        ")
});

/// Words that point at what the agent just did and say it was wrong, wherever
/// they fall: a correction on their own.
static WRONG: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b(?:why\s+did\s+you|put\s+it\s+back|change\s+(?:it|that|this)\s+to|that'?s\s+(?:not|wrong)|isn'?t\s+(?:how|what)|too\s+(?:long|short|big|small|many|much|clever|complicated)|not\s+like\s+that|i\s+said)\b
        ")
});

/// Words that point at what the agent just did, wherever they fall: with a
/// rule said too, a correction.
static POINTS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?ix)
        \b(?:no|not\s+(?:like\s+)?(?:that|this)|instead|again|you\s+(?:did|added|used|put|made|wrote|changed|removed|deleted|left))\b
        | ,\s*not\b
        ")
});

/// Whether a message the person sent their agent while it worked corrects
/// it ("no, use a loop here", "that should exit 1, not 2"), rather than
/// asking for something new ("Always show the date", "How can we make
/// fewer debriefs?"). A first guess, read from its words alone: it opens
/// with a no, says what was just done was wrong, or says a rule while
/// pointing at what was just done. A message that asks for something new,
/// a question or a request, corrects only when it also says no to what was
/// done ("Make it red, not blue"); one opening as a question ("Do we…",
/// "Is…", "What…") is asking too.
pub fn corrects(text: &str) -> bool {
    let t = text.trim().replace('’', "'");
    if t.is_empty() || t.chars().count() > MOST_CORRECTION {
        return false;
    }
    let opening = FILLER.replace(&t, "");
    if ASKS.is_match(&t) || ASKS.is_match(&opening) {
        return SAYS_NO.is_match(&opening) || NOT_THAT.is_match(&t);
    }
    OPENS.is_match(&opening) || WRONG.is_match(&t) || (RULES.is_match(&t) && POINTS.is_match(&t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrections_are_told_from_requests() {
        for said in [
            "no, use a loop here",
            "That should exit 1, not 2",
            "don't add #[allow], fix the warning",
            "We use thiserror for errors",
            "Not that: the breaker opens after five failures",
            "You should use a loop here instead",
            "Why did you add a config setting for that?",
            "That's not how we name tests",
            "Too clever. Write it out.",
            "I said thiserror",
            "Always show the date, not the time",
            // Real ones.
            "No, open the breaker after five failures, not three",
            "wait what that's from the old app I think that screenshot??",
            "Could you put it back the way it was?",
            "ok, no, keep the old name",
        ] {
            assert!(corrects(said), "{said}");
        }
        // A rule said with nothing pointed at is a request.
        for asked in [
            "Add retries to the fetch command",
            "Thanks, looks good",
            "Always show the date",
            "Please always run the tests before you hand over",
            "You should add a test for the empty case too",
            "We should prefer small commits in this repo",
            // Something new, a feature or a question, with no "no, not that".
            "I've realised from all our work today there are soo many debriefs and it's not good, it's too much and feels like work. How can we make it such that agents create less debriefs overall by combining related work into one debrief etc, would be a better experience",
            "How can we make it such that agents create less debriefs?",
            "Can you also add a dark mode?",
            "and we need to add just the debrief half of the screen to always have the answer input higher up the page",
            "Let's do the site next",
            "What if home showed one debrief a day?",
            "Actually, could we keep the list as it is and add a filter?",
            "Also add a test for the empty case",
            // A question, however it goes on: never a correction.
            "do we need the hook or does the hook need to be updated to say hand your work over",
            "Is the hook still needed after this?",
            "ok, what does the learn job do with this",
        ] {
            assert!(!corrects(asked), "{asked}");
        }
        assert!(!corrects(&"no ".repeat(400)));
    }
}

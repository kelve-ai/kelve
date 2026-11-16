"""model2vec's own vectors for potion-base-8M, for a set of texts, which kelve's Rust test
(tests/matching.rs) matches to 1e-4. Written by this, from the data beside it:

    python -I reference.py reference.json      # with model2vec 0.10 installed
"""
import json, sys
from pathlib import Path
from model2vec import StaticModel
D = Path(__file__).parent
T = json.load(open(D/"tests.json")); O = json.load(open(D/"ordinary.json")); E = json.load(open(D/"examples.json"))
texts = [t["text"] for t in T[::14]] + [o["text"] for o in O[::40]] + [E[k]["fires"][0]["text"] for k in list(E)[::5]]
texts += [
    "Café au lait, naïve façade — résumé.",
    "中文测试 mixed with English",
    "Emoji 🦀 and ✨ in a sentence",
    "x² + y² = z²; λ → ∞",
    "fn main() { println!(\"{}\", a?.b); } // TODO(ada): don't",
    "SELECT * FROM users WHERE id = 42; DROP TABLE x;",
    "supercalifragilisticexpialidociousantidisestablishmentarianism " * 3,
    "a" * 150 + " short",
    "Zero​width and soft­hyphen and tab\there",
    "ΣΊΣΥΦΟΣ ΟΔΥΣΣΕΎΣ",
    "Ünïcödé ÀÉÎÕÜ ß ﬁ ligature",
    "",
    "   ",
    "word " * 900,
]
m = StaticModel.from_pretrained("minishlab/potion-base-8M")
vs = m.encode(texts)
json.dump([{"text": t, "vector": [round(float(x), 7) for x in v]} for t, v in zip(texts, vs)], open(D / sys.argv[1], "w"), ensure_ascii=False)
print(len(texts))

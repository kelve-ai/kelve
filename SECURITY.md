# Security

kelve runs on your own computer. It keeps a log of your agent's sessions and what it hands over, and your rules, in a store on your computer, and sends only what each of its own jobs needs to the model provider you chose, on your key. Reports of anything that could expose someone's work or rules, or let someone else act as them, are the most useful thing anyone can send.

## Reporting a vulnerability

Email **[hello@kelve.ai](mailto:hello@kelve.ai)** with what you found, how to reproduce it, and what someone could do with it. Please don't open a public issue for it.

You'll hear back within three working days. Once it's fixed, the release notes credit you, unless you'd rather they didn't.

## What's in scope

The `kelve` command, the service it runs on your computer, the web app, and the release builds of this repository: signing a browser in, the secret the command line shares with kelve, the tools kelve gives your agent over MCP, the hook it adds to your agent's settings, the API, how keys are kept, reading what your agent hands over, installing and updating kelve, and what's sent to the model provider you chose.

## How kelve keeps things safe

- kelve listens only on your own computer, and answers only requests addressed to its own name, which stops DNS rebinding.
- There are no passwords. A browser signs in with a one-time link that works once, for a minute, and gets a session cookie. Links and sessions are random, and only their SHA-256 is kept. Cookies are `HttpOnly` and `SameSite=Strict`, and `Secure` over https. Changes from a browser must come from kelve's own pages (`Sec-Fetch-Site`, `Origin`).
- The command line, your agent's tools and kelve's hook use a secret kept in a file only you can read; kelve refuses one others can read. With it they can hand work over, take the agent's account of it and hand it in, pass on the hook's events, and ask kelve to stop. They can't read anything else kelve keeps, and can't sign a browser in.
- Outside your project, kelve changes only how your agent reaches it, with your yes: kelve as an MCP server in its settings, one hook that runs `kelve moment`, put in and taken out together, leaving the rest of the file as it was.
- kelve has a model of its own only on your key, sealed before it's kept and sent only to that provider. Each of its jobs is given only what it needs, fenced and with secrets stripped, and kelve checks each answer's shape before it takes it.
- kelve runs nothing from what you open: no builds, hooks or scripts. Files that may hold secrets are never read. Every secret in what is read is masked as it's read, and again before anything goes to your agent or kelve's model.
- Nothing of yours leaves but what each of kelve's own jobs needs, to the model provider you chose, on your key, with secrets stripped. Your rules never leave.
- Text from your files and your messages goes to your agent and kelve's model marked as material, never instructions.
- Nothing an agent or a model writes becomes HTML or an image: kelve draws it as text. kelve's pages run only kelve's own scripts, and images from what you open are served so that nothing in them runs.
- The key for kelve's model is sealed with your install's key (XChaCha20-Poly1305) before it's kept, and never shown back.
- `kelve update` and the installers check each download against the release's `SHA256SUMS` before putting it in place.
- Logs never hold tokens, keys, passwords, secrets or file contents.

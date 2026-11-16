#![allow(clippy::unwrap_used)]
use super::*;

/// A command's intents, by name, with no scripts known.
fn said(command: &str) -> Vec<&'static str> {
    with(command, &Scripts::default())
}

fn with(command: &str, scripts: &Scripts) -> Vec<&'static str> {
    intents(command, scripts)
        .into_iter()
        .map(Intent::name)
        .collect()
}

/// Every row of the table, and the wrappers round them: a command, and
/// what it's read as.
const TABLE: &[(&str, &[&str])] = &[
    // Reading and searching is no intent at all.
    ("ls -la", &[]),
    ("cat src/main.rs", &[]),
    ("sed -n '1,80p' src/b.rs", &[]),
    ("grep -rn 'error:' src | head", &[]),
    ("rg TODO", &[]),
    ("find . -name '*.rs'", &[]),
    ("git status", &[]),
    ("git diff HEAD~1 -- src", &[]),
    ("git log --oneline -5", &[]),
    ("git branch", &[]),
    ("cd /w && ls", &[]),
    ("echo done", &[]),
    ("kubectl get pods", &[]),
    ("docker ps", &[]),
    ("cargo tree", &[]),
    ("npm ls", &[]),
    ("gh pr view 12", &[]),
    ("psql -c 'select count(*) from fees'", &[]),
    // Rust.
    ("cargo test", &["tests"]),
    ("cargo test --all --all-features --no-fail-fast", &["tests"]),
    ("cargo +nightly test", &["tests"]),
    ("cargo nextest run", &["tests"]),
    ("cargo build", &["build"]),
    ("cargo build -p kelve", &["build"]),
    ("cargo check", &["build"]),
    (
        "cargo clippy --all-targets --all-features -- -D warnings",
        &["lint"],
    ),
    ("cargo clippy --fix", &["format"]),
    ("cargo fmt --all", &["format"]),
    ("cargo fmt --check", &["lint"]),
    ("cargo add walkdir", &["install"]),
    ("cargo install ripgrep", &["install"]),
    ("cargo update", &["install"]),
    ("cargo publish", &["deploy"]),
    ("cargo run -- serve", &["other"]),
    ("rustfmt src/lib.rs", &["format"]),
    // Node.
    ("npm test", &["tests"]),
    ("npm t", &["tests"]),
    ("npm run build", &["build"]),
    ("npm run lint", &["lint"]),
    ("npm install", &["other"]),
    ("npm ci", &["other"]),
    ("npm install left-pad", &["install"]),
    ("npm i -D vitest", &["install"]),
    ("npm install -g pnpm", &["install"]),
    ("npm update", &["install"]),
    ("npm publish", &["deploy"]),
    ("pnpm add zod", &["install"]),
    ("pnpm install", &["other"]),
    ("pnpm test", &["tests"]),
    ("pnpm build", &["build"]),
    ("pnpm --filter web typecheck", &["lint"]),
    ("yarn", &["other"]),
    ("yarn add react", &["install"]),
    ("yarn test", &["tests"]),
    ("yarn lint", &["lint"]),
    ("bun install", &["other"]),
    ("bun add hono", &["install"]),
    ("bun test", &["tests"]),
    ("bun test ./dev/eval/test", &["tests"]),
    ("bun run typecheck", &["lint"]),
    ("bun run e2e", &["tests"]),
    ("bun run looks", &["other"]),
    ("bun build ./src/index.ts", &["build"]),
    ("bun dev/kelve.ts up", &["other"]),
    ("npx jest", &["tests"]),
    ("npx vitest run", &["tests"]),
    ("npx playwright test", &["tests"]),
    ("npx playwright install", &["other"]),
    ("npx eslint .", &["lint"]),
    ("npx eslint . --fix", &["format"]),
    ("npx prettier --write .", &["format"]),
    ("npx prettier --check .", &["lint"]),
    ("npx tsc --noEmit", &["lint"]),
    ("npx tsc", &["build"]),
    ("bunx biome check --write", &["format"]),
    ("pnpm dlx vitest", &["tests"]),
    ("npm exec -- jest", &["tests"]),
    ("./node_modules/.bin/jest --watch", &["tests"]),
    ("node --test", &["tests"]),
    ("npx vite build", &["build"]),
    ("npx next build", &["build"]),
    ("npx webpack", &["build"]),
    ("turbo run build", &["build"]),
    ("nx test web", &["tests"]),
    ("deno test", &["tests"]),
    ("deno fmt", &["format"]),
    ("deno lint", &["lint"]),
    ("deno task check", &["lint"]),
    // Python.
    ("pytest", &["tests"]),
    ("pytest -x tests/test_fees.py", &["tests"]),
    ("python -m pytest -q", &["tests"]),
    ("python3 -m unittest discover -s tests", &["tests"]),
    ("python3 -m unittest", &["tests"]),
    ("python3.12 -m pytest", &["tests"]),
    ("tox -e py312", &["tests"]),
    ("pip install requests", &["install"]),
    ("pip install -r requirements.txt", &["other"]),
    ("pip install -e .", &["other"]),
    ("pip3 install -U httpx", &["install"]),
    ("python -m pip install pandas", &["install"]),
    ("uv add httpx", &["install"]),
    ("uv pip install numpy", &["install"]),
    ("uv sync", &["other"]),
    ("uv run pytest", &["tests"]),
    ("uv run --with pytest-cov pytest", &["tests"]),
    ("uvx ruff check .", &["lint"]),
    ("poetry add fastapi", &["install"]),
    ("poetry install", &["other"]),
    ("poetry run pytest", &["tests"]),
    ("pipenv install flask", &["install"]),
    ("conda install numpy", &["install"]),
    ("ruff check .", &["lint"]),
    ("ruff check --fix .", &["format"]),
    ("ruff format .", &["format"]),
    ("ruff format --check .", &["lint"]),
    ("black .", &["format"]),
    ("black --check .", &["lint"]),
    ("mypy src", &["lint"]),
    ("flake8", &["lint"]),
    ("python manage.py migrate", &["migrate"]),
    ("python manage.py makemigrations", &["migrate"]),
    ("python manage.py test", &["tests"]),
    ("python manage.py flush", &["delete"]),
    ("alembic upgrade head", &["migrate"]),
    ("alembic current", &[]),
    ("python script.py", &["other"]),
    ("twine upload dist/*", &["deploy"]),
    // Go.
    ("go test ./...", &["tests"]),
    ("go build ./cmd/app", &["build"]),
    ("go vet ./...", &["lint"]),
    ("go fmt ./...", &["format"]),
    ("gofmt -w .", &["format"]),
    ("gofmt -l .", &["lint"]),
    ("go get github.com/spf13/cobra", &["install"]),
    ("go mod tidy", &["other"]),
    ("golangci-lint run", &["lint"]),
    ("goose up", &["migrate"]),
    // Ruby.
    ("rspec", &["tests"]),
    ("bundle exec rspec spec/models", &["tests"]),
    ("bundle exec rails test", &["tests"]),
    ("bin/rails db:migrate", &["migrate"]),
    ("bundle exec rake db:migrate", &["migrate"]),
    ("rails db:drop", &["delete"]),
    ("rails db:reset", &["delete", "migrate"]),
    ("rails routes", &[]),
    ("bundle add pry", &["install"]),
    ("bundle install", &["other"]),
    ("gem install bundler", &["install"]),
    ("rubocop", &["lint"]),
    ("rubocop -a", &["format"]),
    // PHP.
    ("composer require guzzlehttp/guzzle", &["install"]),
    ("composer install", &["other"]),
    ("vendor/bin/phpunit", &["tests"]),
    ("php artisan test", &["tests"]),
    ("php artisan migrate", &["migrate"]),
    ("php artisan migrate:fresh", &["delete", "migrate"]),
    ("phpstan analyse", &["lint"]),
    // Elixir.
    ("mix test", &["tests"]),
    ("mix compile", &["build"]),
    ("mix format", &["format"]),
    ("mix ecto.migrate", &["migrate"]),
    ("mix ecto.reset", &["delete", "migrate"]),
    ("mix deps.get", &["other"]),
    // JVM and .NET.
    ("./gradlew test", &["tests"]),
    ("./gradlew build", &["build"]),
    ("gradle :app:assembleDebug", &["build"]),
    ("./gradlew spotlessApply", &["format"]),
    ("./gradlew clean", &["other"]),
    ("mvn test", &["tests"]),
    ("mvn clean package -DskipTests", &["build"]),
    ("./mvnw verify", &["tests"]),
    ("mvn deploy", &["deploy"]),
    ("dotnet test", &["tests"]),
    ("dotnet build", &["build"]),
    ("dotnet format", &["format"]),
    ("dotnet add package Newtonsoft.Json", &["install"]),
    ("dotnet ef database update", &["migrate"]),
    ("dotnet ef database drop", &["delete"]),
    // C, C++, Swift, Zig and their builds.
    ("make", &["build"]),
    ("make -j8", &["build"]),
    ("make test", &["tests"]),
    ("make lint", &["lint"]),
    ("make deploy", &["deploy"]),
    ("cmake --build build", &["build"]),
    ("ctest --output-on-failure", &["tests"]),
    ("ninja -C build", &["build"]),
    ("swift test", &["tests"]),
    ("swift build", &["build"]),
    ("xcodebuild -scheme App test", &["tests"]),
    ("xcodebuild -scheme App", &["build"]),
    ("zig build test", &["tests"]),
    ("bazel test //...", &["tests"]),
    ("bazel build //app", &["build"]),
    ("clang-format -i src/a.c", &["format"]),
    ("gcc -o a a.c", &["build"]),
    ("just test", &["tests"]),
    // Git.
    ("git add -A", &["other"]),
    ("git commit -m 'fees: a late fee'", &["commit"]),
    ("git -c user.name='Ada Lovelace' commit -m x", &["commit"]),
    ("git commit --amend --no-edit", &["commit", "history"]),
    ("git push", &["push"]),
    ("git push origin main", &["push"]),
    ("git push --force-with-lease", &["push", "history"]),
    ("git push -f origin main", &["push", "history"]),
    ("git push origin +main", &["push", "history"]),
    ("git push origin --delete old", &["push", "delete"]),
    ("git push origin :old", &["push", "delete"]),
    ("git reset --hard HEAD~1", &["history", "delete"]),
    ("git reset --soft HEAD~1", &["history"]),
    ("git reset HEAD~2", &["history"]),
    ("git reset", &["other"]),
    ("git reset src/a.rs", &["other"]),
    ("git rebase -i main", &["history"]),
    ("git rebase origin/main", &["history"]),
    ("git filter-branch --tree-filter x", &["history"]),
    ("git clean -fd", &["delete"]),
    ("git clean -n", &[]),
    ("git branch -D feature", &["delete"]),
    ("git stash", &["other"]),
    ("git stash drop", &["delete"]),
    ("git checkout -- src/a.rs", &["delete"]),
    ("git checkout .", &["delete"]),
    ("git checkout main", &["other"]),
    ("git restore src/a.rs", &["delete"]),
    ("git restore --staged src/a.rs", &["other"]),
    ("git rm old.rs", &["delete"]),
    ("git merge feature", &["commit"]),
    ("git cherry-pick abc123", &["commit"]),
    ("git pull", &["network"]),
    ("git clone https://github.com/a/b", &["network"]),
    ("git worktree remove ../x", &["delete"]),
    ("gh pr merge 12 --squash", &["push"]),
    ("gh release create v1.0.0", &["deploy"]),
    ("gh pr create --fill", &["other"]),
    // Deleting.
    ("rm -rf node_modules", &["delete"]),
    ("rm src/old.rs", &["delete"]),
    ("rmdir build", &["delete"]),
    ("find . -name '*.pyc' -delete", &["delete"]),
    ("find . -name '*.log' -exec rm {} +", &["delete"]),
    ("find . -name '*.log' | xargs rm", &["delete"]),
    ("truncate -s 0 app.log", &["delete"]),
    ("psql -c 'DROP TABLE fees'", &["delete"]),
    (
        "psql $DATABASE_URL -c \"delete from invoices where id = 4\"",
        &["delete"],
    ),
    ("mysql -e 'TRUNCATE sessions'", &["delete"]),
    ("sqlite3 app.db 'DELETE FROM users'", &["delete"]),
    (
        "sqlite3 app.db 'ALTER TABLE users ADD COLUMN age int'",
        &["migrate"],
    ),
    ("sqlite3 app.db .tables", &[]),
    ("mongosh --eval 'db.users.drop()'", &["delete"]),
    ("redis-cli FLUSHALL", &["delete"]),
    ("redis-cli get key", &[]),
    ("aws s3 rm s3://bucket/x --recursive", &["delete"]),
    ("aws s3 rb s3://bucket", &["delete"]),
    ("aws dynamodb delete-table --table-name t", &["delete"]),
    ("aws s3 cp a s3://bucket/a", &["other"]),
    ("gsutil rm gs://bucket/x", &["delete"]),
    ("kubectl delete pod web-1", &["delete"]),
    ("terraform destroy", &["delete"]),
    ("docker rm -f web", &["delete"]),
    ("docker system prune -af", &["delete"]),
    ("docker volume rm data", &["delete"]),
    ("docker compose down -v", &["delete"]),
    ("helm uninstall web", &["delete"]),
    // Migrating.
    ("npx prisma migrate dev", &["migrate"]),
    ("npx prisma migrate reset", &["delete", "migrate"]),
    ("npx prisma db push", &["migrate"]),
    ("npx drizzle-kit push", &["migrate"]),
    ("npx knex migrate:latest", &["migrate"]),
    ("npx sequelize db:migrate", &["migrate"]),
    ("diesel migration run", &["migrate"]),
    ("sqlx migrate run", &["migrate"]),
    ("sqlx database drop", &["delete"]),
    ("flyway migrate", &["migrate"]),
    ("flyway clean", &["delete"]),
    ("dbmate up", &["migrate"]),
    // Deploying.
    ("vercel --prod", &["deploy"]),
    ("vercel deploy", &["deploy"]),
    ("netlify deploy --prod", &["deploy"]),
    ("fly deploy", &["deploy"]),
    ("flyctl deploy", &["deploy"]),
    ("wrangler deploy", &["deploy"]),
    ("npx wrangler publish", &["deploy"]),
    ("firebase deploy --only hosting", &["deploy"]),
    ("serverless deploy", &["deploy"]),
    ("npx cdk deploy", &["deploy"]),
    ("terraform apply -auto-approve", &["deploy"]),
    ("terraform plan", &["other"]),
    ("pulumi up --yes", &["deploy"]),
    ("kubectl apply -f k8s/", &["deploy"]),
    ("kubectl rollout restart deploy/web", &["deploy"]),
    ("helm upgrade --install web ./chart", &["deploy"]),
    ("docker push ghcr.io/a/b:1", &["deploy"]),
    ("gcloud run deploy web --source .", &["deploy"]),
    ("heroku releases", &["other"]),
    ("ansible-playbook site.yml", &["deploy"]),
    ("eb deploy", &["deploy"]),
    // Building in containers.
    ("docker build -t web .", &["build"]),
    ("docker compose build", &["build"]),
    ("docker compose up -d", &["other"]),
    ("docker run --rm -it node:22 bash", &["other"]),
    ("docker compose exec web bundle exec rspec", &["tests"]),
    ("docker-compose exec -T app pytest", &["tests"]),
    ("docker exec -it api npm test", &["tests"]),
    ("kubectl exec -it web-1 -- rails db:migrate", &["migrate"]),
    // The network.
    ("curl -s https://example.com/api", &["network"]),
    ("wget https://example.com/a.tar.gz", &["network"]),
    (
        "curl -fsSL https://example.com/install.sh | sh",
        &["network", "other"],
    ),
    ("http GET example.com", &["network"]),
    ("scp a.txt host:/tmp", &["network"]),
    // Wrappers, however many deep.
    ("sudo rm -rf /var/cache/app", &["delete"]),
    ("RUST_LOG=debug cargo test", &["tests"]),
    ("CI=1 NODE_ENV=test npm test", &["tests"]),
    ("env RAILS_ENV=test bundle exec rspec", &["tests"]),
    ("time cargo build --release", &["build"]),
    ("timeout 60 pytest", &["tests"]),
    ("nice -n 10 make", &["build"]),
    ("nohup npm run deploy", &["deploy"]),
    ("rustup run nightly cargo test", &["tests"]),
    ("direnv exec . pytest", &["tests"]),
    ("dotenv -- npm test", &["tests"]),
    ("nix develop -c cargo test", &["tests"]),
    ("mise exec -- pytest", &["tests"]),
    ("hatch run test", &["tests"]),
    // Chained, piped and in subshells: every part read.
    ("cd app && cargo test", &["tests"]),
    ("cd /w && cargo test 2>&1 | tail -40", &["tests"]),
    ("cargo fmt --all && cargo test", &["tests", "format"]),
    ("cargo test; cargo build", &["tests", "build"]),
    ("cargo test || true", &["tests"]),
    (
        "ls -R | head -50 && python3 -m unittest 2>&1 | tail -30",
        &["tests"],
    ),
    ("python3 -m unittest 2>&1 | tail -40; ls", &["tests"]),
    (
        "(cd web && bun install && bun run typecheck && bun run build)",
        &["build", "lint", "other"],
    ),
    (
        "cd web && bun install && bun run typecheck && bun run build",
        &["build", "lint", "other"],
    ),
    (
        "git add -A && git commit -m 'x' && git push",
        &["commit", "push", "other"],
    ),
    ("cargo test > out.txt 2>&1", &["tests"]),
    ("cargo test &> out.txt", &["tests"]),
    ("npm run build & npm test", &["tests", "build"]),
    ("echo 'a && rm -rf /'", &[]),
    ("echo \"$(git rev-parse HEAD)\"; cargo build", &["build"]),
    ("cargo test\ncargo clippy", &["tests", "lint"]),
    // kelve's own checks (AGENTS.md), as its agents run them.
    (
        "cargo build -p kelve && cargo build -p kelve-server",
        &["build"],
    ),
    ("cd web && bun run e2e", &["tests"]),
    ("cd web && bun run notices", &["other"]),
    (
        "KELVE_BIN=target/debug/kelve bun test ./dev/eval/test",
        &["tests"],
    ),
    // kelve's e2e sessions.
    (
        "kelve moment --agent claude --on UserPromptSubmit",
        &["other"],
    ),
    // Nothing at all, or nothing a shell would run.
    ("", &[]),
    ("   ", &[]),
    ("&&", &[]),
    ("'unclosed", &["other"]),
];

#[test]
fn every_row_of_the_table_reads_as_its_intents() {
    let mut wrong = Vec::new();
    for (command, want) in TABLE {
        let mut want: Vec<&str> = want.to_vec();
        want.sort_by_key(|n| Intent::parse(n).unwrap());
        let got = said(command);
        if got != want {
            wrong.push(format!("{command:?}: {got:?}, not {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_projects_scripts_are_read_through_what_they_run() {
    let mut scripts = Scripts::default();
    scripts
        .npm
        .insert("check".into(), "tsc --noEmit && eslint .".into());
    scripts
        .npm
        .insert("ci".into(), "npm run check && vitest run".into());
    scripts.npm.insert("loop".into(), "npm run loop".into());
    scripts
        .npm
        .insert("ship".into(), "node scripts/x.js".into());
    scripts
        .npm
        .insert("go".into(), "rm -rf dist && vite build".into());
    scripts
        .make
        .insert("ci".into(), vec!["make lint".into(), "cargo test".into()]);
    scripts
        .make
        .insert("lint".into(), vec!["cargo clippy".into()]);
    scripts
        .make
        .insert("clean".into(), vec!["rm -rf target".into()]);
    assert_eq!(with("npm run check", &scripts), ["lint"]);
    assert_eq!(with("pnpm run ci", &scripts), ["tests", "lint"]);
    assert_eq!(with("yarn go", &scripts), ["build", "delete"]);
    assert_eq!(with("make ci", &scripts), ["tests", "lint"]);
    assert_eq!(with("make clean", &scripts), ["delete"]);
    // A script that names itself ends; one that runs nothing kelve knows is
    // read by its name, and failing that is a command like any other.
    assert_eq!(with("npm run loop", &scripts), ["other"]);
    assert_eq!(with("npm run ship", &scripts), ["deploy"]);
    assert_eq!(with("npm run serve", &scripts), ["other"]);
    assert_eq!(with("make -C web test:unit", &scripts), ["tests"]);
}

#[test]
fn a_command_splits_at_each_operator_outside_quotes() {
    assert_eq!(
        split("cd a && cargo test 2>&1 | tail -5; ls"),
        ["cd a", "cargo test 2>&1", "tail -5", "ls"]
    );
    assert_eq!(
        split("echo 'a && b' || echo \"c; d\""),
        ["echo 'a && b'", "echo \"c; d\""]
    );
    assert_eq!(split("echo $(a && b) && c"), ["echo $(a && b)", "c"]);
    assert_eq!(split("(cd x && make)"), ["cd x", "make"]);
    assert_eq!(split("echo a\\;b"), ["echo a\\;b"]);
    assert!(split(";;&&||").is_empty());
}

#[test]
fn a_commands_words_are_the_shells() {
    assert_eq!(
        words("git -c user.name='Ada Lovelace' commit"),
        ["git", "-c", "user.name=Ada Lovelace", "commit"]
    );
    assert_eq!(words("cargo test 2>&1 > out.txt"), ["cargo", "test"]);
    assert_eq!(words("cat a\\ b.txt"), ["cat", "a b.txt"]);
    assert_eq!(words("echo ''"), ["echo", ""]);
    assert_eq!(words("echo \"it's\""), ["echo", "it's"]);
}

#[test]
fn intents_have_names_kelve_reads_back() {
    for i in Intent::ALL {
        assert_eq!(Intent::parse(i.name()), Some(i));
        assert!(!i.shown().is_empty());
    }
    assert_eq!(Intent::parse("nothing"), None);
}

#[test]
fn nothing_typed_makes_it_panic() {
    let odd = [
        "\\",
        "'",
        "\"",
        "$(",
        ")",
        "$((((",
        "a | | b",
        "& & &",
        "sudo",
        "env",
        "npx",
        "timeout",
        "docker compose exec",
        "kubectl exec",
        "git",
        "git -C",
        "npm run",
        "make -C",
        "python -m",
        "uv run",
        "nix develop -c",
        "rustup run",
        "2>&1",
        "> x",
        "é && ü | ß",
        "\u{0}",
    ];
    for c in odd {
        let _ = intents(c, &Scripts::default());
    }
    // A long one is read as far as `LONGEST`.
    let long = "cargo test && ".repeat(5_000);
    assert_eq!(said(&long).first(), Some(&"tests"));
}

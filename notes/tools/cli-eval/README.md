# Evaluating `halo-note --cli` with agents

Measures whether agents can use the CLI from its guide alone: each agent
gets `halo-note --cli skill`, the seven tasks in `tasks.md` and a library of its own,
and `check.py` then reads what it left behind. Results and what changed
because of them are in [docs/design/CLI.md](../../docs/design/CLI.md#评估).

```sh
cargo build --release -p halo_cli
tools/cli-eval/build.sh /tmp/halo-eval/haiku/lib
```

Give each agent a wrapper so that it can only reach its own library:

```sh
printf '#!/bin/sh\nexport HALO_NOTES_HOME=%s\nexec %s "$@"\n' /tmp/halo-eval/haiku/lib "$PWD/target/release/halo-note-cli" > /tmp/halo-eval/haiku/halo-note-cli
chmod +x /tmp/halo-eval/haiku/halo-note-cli
```

Prompt each agent with `tasks.md`, giving the wrapper as HALO and a scratch
folder as WORKDIR. Ask for the final report the file describes. Then:

```sh
python3 tools/cli-eval/check.py /tmp/halo-eval/*/lib
```

The last check, mentions in task 7, is a bonus: the task asks only for a list of the new documents.

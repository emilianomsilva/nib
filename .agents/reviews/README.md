# Agent Review Evidence

A task may be marked `done` only after its acceptance criteria, focused
tests, dependency review, and relevant verification are recorded here or in a
linked task-specific review file. A passing static build or mocked client test
is not deployment evidence.

Use this format for new reviews:

```text
## <task id>
- Scope:
- Evidence:
- Contract/data-loss/security review:
- Limitations:
- Decision: done | debug | failed
```

For deployment/frontend tasks, record multipart-aware Compose and real-browser
evidence. Do not claim container smoke coverage when Podman is unavailable.
Record the environment limitation and leave the deployment quality-gate task
unfinished.

# OpenRecover AI Agent Rules

These rules apply to every AI agent working in this repository.

## Mandatory progress logging

1. Read `progress.md` before starting work.
2. After every command is executed, append a concise entry to `progress.md`.
3. After every source-code, configuration, documentation, test, or other repository
   change, append a concise entry to `progress.md`.
4. Record successful and failed commands. A failure must include the meaningful
   error and whether it was fixed or remains unresolved.
5. Include the affected file or subsystem and the observed result. Do not record
   only an intention or plan.
6. Log immediately after the action. Do not wait until the end of the task and do
   not silently rewrite past entries.
7. Several files changed together in one atomic edit may share one log entry, but
   separate commands require separate entries.
8. Never log passwords, access tokens, private keys, personal device identifiers,
   acquired user content, or other secrets. Redact sensitive command arguments.
9. Keep the log descriptive and human-readable. Do not paste source code or large
   command outputs into it.
10. Before ending a task, verify that `progress.md` includes the last command and
    last change made during that task.

## Required entry format

Use this structure beneath `## Activity after introducing this log`:

```text
### YYYY-MM-DD HH:MM — Short action title

- Agent: name or AI agent.
- Action: command or change in plain language, with secrets removed.
- Affected: files, crates, or subsystem.
- Result: success, failure, test result, or unresolved issue.
```

Updating `progress.md` to record an action does not require a second recursive log
entry about the logging edit itself. This exception prevents an infinite logging
loop. If a command is used only to verify that the log was updated, record that
verification in the same entry or in the next entry.

## Forensic and repository safeguards

- Preserve upstream `androidqf` and `testdisk` source trees.
- Use read-only acquisition and scanning unless the user explicitly authorizes a
  safe, scoped alternative.
- Never root a device, unlock a bootloader, flash firmware, bypass authentication,
  or silently change device settings.
- Treat acquired images and media as untrusted input and retain source offsets,
  hashes, provenance, and limitations.
- Never describe a signature hit as a successfully recovered file without
  structural and, where available, decoder validation.
- Keep implementation-status documentation truthful. A scaffold or interface is
  not a completed feature.


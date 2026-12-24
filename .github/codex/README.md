# Codex on GitHub

Add an OpenAI API key as the `OPENAI_API_KEY` repository secret under **Settings → Secrets and variables → Actions**. The workflows take effect once they are on the default branch. [OpenAI Codex Action](https://learn.chatgpt.com/docs/github-action)

## Ask in a comment

Start a new issue comment, PR conversation comment, or inline PR review comment with `@codex` followed by a question or request. For example, write `@codex What would be a focused regression test for this change?` GitHub’s **Maintain** and **Admin** repository roles can invoke the command. Codex answers in the issue or PR conversation with a link to the triggering comment, or replies in the same inline review thread. GitHub’s fork workflow approval rules may apply to inline review comments.

## Run automatically on open

- Edit [new-issue.md](new-issue.md) to change the request sent when an issue opens.
- Edit [new-pull-request.md](new-pull-request.md) to change the request sent when a PR opens, including PRs from forks.

Changes apply to future events. Empty a prompt file to turn off its automatic task. The defaults triage new issues and review new PRs. Codex uses a read-only checkout and posts its answer as a comment. PR reviews use the changed-file list and available patch excerpts from GitHub.

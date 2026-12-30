<div align="center">
<img src="images/logo.svg" width="96" alt="DuckyProbe logo">

# DuckyProbe

An AI that looks for security weaknesses in your own website.

**[Download duckyprobe.zip](https://github.com/BananaSpaGetti/duckyprobe/releases/latest/download/duckyprobe.zip)** · [How to start](#quick-start) · [How it works](#how-it-works) · [Before you use it](#before-you-use-it)
</div>

![Findings page: how serious, where, and the proof](images/app-findings.png)

## Versions

- **Released (v2.0.00):** the download link above. It works only with an API key from the person who told you about DuckyProbe.
- **Beta (v2.1.02):** [download it here](https://github.com/BananaSpaGetti/duckyprobe/releases/tag/v2.1.02). It lets you use your own API key or an AI on your own PC, and it can update itself. It is still being tested, so some things may not work yet.

## You need

- Windows 10/11 and [Docker Desktop](https://www.docker.com/products/docker-desktop/)
- About 10 GB of free disk space (25 GB if it has to build the program from source)
- An AI: [one on your PC, an online one with your own key, or a key from the person who told you about DuckyProbe](#which-ai)

## Quick start

![Four steps: start, password and AI, link, results](images/how-to-start.png)

The first start downloads about 2 GB. If that is not possible, it builds the program from source instead, which takes 15-40 minutes. You can close the window; opening `1-start.cmd` again continues.

When there is a new version, `1-start.cmd` tells you and asks whether to install it. `5-update.cmd` switches automatic updates on or off. When they are off, DuckyProbe does not contact GitHub to look for a new version. You can also update by hand: unzip the new version over the old folder and open `1-start.cmd`. Your tests and findings stay.

For your first test, just press Enter when it asks for a link. It then tests a practice shop that runs on your own PC.

If Windows warns you about a `.cmd` file, open it in Notepad first. They are all plain text.

## Which AI

The first start asks for one API key and finds out by itself which service it is for. No key? Press Enter to use an AI on your own PC. `4-key.cmd` changes it later.

| | An AI on your PC | An online AI, with your own key | A key from the person who told you about DuckyProbe |
| --- | --- | --- | --- |
| **Works with** | Ollama, LM Studio, llama-server, or another server that works like OpenAI | OpenRouter, OpenAI, Anthropic, Google Gemini, or another service that works like OpenAI | That person's AI only |
| **You type** | Its port, the context size and the model | The key and the model name | The key |
| **Who receives what the AI reads** | Nobody. It stays on your PC. | The service you chose. Nothing goes to the maker of DuckyProbe. | That person's PC, where it is stored |
| **Cost** | None, but it needs a strong graphics card | The service may charge you | Ask that person |

**Some services refuse this kind of work.** Anthropic, OpenAI and Google may refuse or stop security testing, even on your own site. Anthropic (Cyber Verification Program) and OpenAI (Trusted Access for Cyber) let you ask for approval. In [one published test](https://aimultiple.com/ai-pentesting) from December 2026, filters stopped several models of these three companies, while MiniMax M4, Kimi K3.1 Pro, GLM-5.4, Qwen3.8 Flash and DeepSeek V4.1 Flash finished their runs. Check the rules of the service you pick.

For an AI on your PC:

- Pick a model that can use tools. Of the models small enough for a home PC, Qwen4 35B A3B finished the same published test.
- Give it a context of at least 64K tokens, better 128K. Ollama uses much less on most PCs: raise the context length in its settings.
- If you can, let it answer 4 requests at once (in Ollama, `OLLAMA_NUM_PARALLEL=4`). This needs more memory. With fewer, tests are slower.

For an online AI:

- Pick a model that can use tools and can read at least 128K tokens at once.
- One test can send many requests. If the service lets you set a spending limit, set it first.

## How it works

![DuckyProbe runs on your PC, asks the AI model for the next step and tests only the site you named](images/how.png)

A command that names any other host is refused, and the test goes on. Nothing outside your site is contacted unless you approve it on the results page.

## What you get

The pictures on this page show a real test of the practice shop that comes with DuckyProbe.

| | |
| --- | --- |
| ![One finding with its explanation and proof](images/proof.png) | ![Live session](images/app-session.png) |
| **Finding:** what is wrong, and the proof | **Sessions:** follow what the AI does, and talk to it |
| ![Exploration graph](images/app-graph.png) | ![Report](images/app-report.png) |
| **Graph:** how one discovery led to the next | **Report:** a summary to copy and share |

## Before you use it

- **Only test your own site, or one whose owner has given you written permission.** Attacking other people's sites is illegal, and the IP address they see is yours.
- Everything the AI reads is sent to whoever runs the AI, including site names, pages and any passwords found during a test. An AI on your PC keeps it there. With your own key, that is the service you chose. With a key from the person who told you about DuckyProbe, that is their PC, and it is stored there. Use test accounts, not real passwords.
- One run may not find everything. No findings does not mean the site is safe.
- `README.txt` has more details and how to uninstall.

## Source and licence

DuckyProbe is a modified version (2026) of [ARTEX v0.7.2](https://github.com/BaaRai/ARTEX) by Autumn-27, BaaRai and contributors, under [AGPL-3.0](LICENSE). The full source is in `source/duckyprobe-src.zip`, and its README lists what was changed.

One of the changes, in full: a command aimed outside the target is refused at once by default instead of waiting for an approval.

![Code of target_wait.go](images/code-example.png)

<details>
<summary>Copy this code</summary>

```go
package intercept

import (
	"os"
	"strconv"
	"strings"
	"time"
)

const TargetNoWaitReason = "this call does not wait for approvals; the request stays open"

const (
	taskTargetWaitEnv        = "DUCKYPROBE_TARGET_WAIT_SECONDS"
	maxTaskTargetWaitSeconds = 3600
)

func TaskTargetWaitBound() time.Duration {
	n, err := strconv.Atoi(strings.TrimSpace(os.Getenv(taskTargetWaitEnv)))
	if err != nil || n <= 0 {
		return 0
	}
	return time.Duration(min(n, maxTaskTargetWaitSeconds)) * time.Second
}
```

</details>

| File | What it is for |
| --- | --- |
| `1-start.cmd` to `5-update.cmd` | Start, test a site, stop, change the AI, updates |
| `duckyprobe.ps1` | The script behind the four files above |
| `compose.yml`, `box/` | The Docker box and its network rules |
| `lab/` | The practice shop |
| `source/` | Full source code and its checksum |

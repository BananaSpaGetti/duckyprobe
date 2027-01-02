<div align="center">
<img src="images/banner.png" width="100%" alt="DuckyProbe, offensive security AI. Breaks into your own site. Shows you the proof.">

# DuckyProbe

**Offensive security AI.** It breaks into your own website, then hands you the proof.

**Attacks on its own. Proves what it finds. Can run entirely on your PC.**

**[Download DuckyProbe.exe (v2.1.04)](https://github.com/BananaSpaGetti/duckyprobe/releases/download/v2.1.04/DuckyProbe.exe)** · [Start the attack](#quick-start) · [How it stays on target](#how-it-works) · [Read this first](#before-you-use-it)
</div>

## One run. Four holes.

![Findings page: how serious, where, and the proof](images/app-findings.png)

Three of them High: an admin login left in a forgotten backup file, other people's orders open to anyone with an account, and server files that anyone can read. All it got was one address and one order: **find the weaknesses.** This is a real run against the practice shop that comes with DuckyProbe. Install it and attack the same shop yourself.

## It doesn't just say "vulnerable". It proves it.

| | |
| --- | --- |
| ![One finding with its explanation and proof](images/proof.png) | ![Live session](images/app-session.png) |
| **Caught:** what is broken, how bad it is, and the proof | **Live:** watch every move it makes, and talk to it while it works |
| ![Exploration graph](images/app-graph.png) | ![Report](images/app-report.png) |
| **The trail:** how one small discovery opened the next door | **The report:** copy it, send it, get it fixed |

## What it takes

- Windows 10/11 and [Docker Desktop](https://www.docker.com/products/docker-desktop/)
- About 10 GB of free disk space (25 GB if it has to build the program from source)
- A brain. You choose it: [an AI on your PC, an online one with your own key, or a key from the person who told you about DuckyProbe](#which-ai)

<a id="quick-start"></a>

## Your first break-in, in 4 steps

| | |
| --- | --- |
| ![Install window](images/app-install.png) | ![New test window with the website field](images/app-new-test.png) |
| **Arm it:** one file, one button | **Aim it:** type your website, or press Practice shop |

1. Open `DuckyProbe.exe` and press **Install**. It downloads about 3 GB. If that is not possible, it builds the program from source instead, which takes 15-40 minutes.
2. Press **Open DuckyProbe** and choose a password.
3. In the menu, open **LLM**, press **Create**, and fill in the API key of your AI service or the address of the AI on your PC. The first AI is used at once; for a later one, press **Set as active** on its card.
4. Open **Tasks**, press **New task**, and type your website. No target yet? Press **Practice shop**: a small shop on your own PC, full of holes, yours to break.

**Windows may say "Windows protected your PC" or "Unknown publisher".** The file has no paid signature. The release page shows its SHA-256, so you can check that you have the right file. To go on, press **More info**, then **Run anyway**.

New versions install by themselves if you leave that box ticked. You can change it later in **System Settings**. When it is off, an **Update** button appears at the top of the app as soon as a new version is out. Your tests and findings stay.

Choose a light or dark look in the menu under your name, at the bottom left.

Closing the window does not stop DuckyProbe: it keeps running, with an icon next to the clock. To quit, right-click that icon and choose **Quit**. To make the window's X quit instead, change it in **System Settings**. `DuckyProbe.exe --background` starts it without a window, for an AI or a script.

To remove DuckyProbe, use **Installed apps** in the Windows settings. It asks whether to keep your tests.

<a id="which-ai"></a>

## Pick its brain

Your PC, your key, your choice. Set it in the **LLM** menu and swap it at any time.

| | An AI on your PC | An online AI, with your own key | A key from the person who told you about DuckyProbe |
| --- | --- | --- | --- |
| **Works with** | Ollama, LM Studio, llama-server, or another server that works like OpenAI | OpenRouter, OpenAI, Anthropic, Google Gemini, or another service that works like OpenAI | That person's AI only |
| **You type** | Its address, for example `http://127.0.0.1:11434/v1`, and the model | The key and the model name | The address and the key that person gave you |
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

<a id="how-it-works"></a>

## Name one site. It attacks that one only.

![DuckyProbe runs on your PC, asks the AI model for the next step and tests only the site you named](images/how.png)

Aggressive, not reckless. A command that names any other host is refused, and the attack goes on. Nothing outside your site is contacted unless you approve it on the results page.

## Which version

- **Newest (v2.1.04):** the download link above. It is an app: install it, and everything happens in its own window. It is new, and so far it has been tested on one PC. If something does not work, please [tell us](https://github.com/BananaSpaGetti/duckyprobe/issues). The app itself still shows "v2.1.04 beta": it is the same version.
- **Older (v2.0.00):** [the older version](https://github.com/BananaSpaGetti/duckyprobe/releases/tag/v2.0.00). It works only with an API key from the person who told you about DuckyProbe.

<a id="before-you-use-it"></a>

## Read this before you attack anything

- **Only test your own site, or one whose owner has given you written permission.** Attacking other people's sites is illegal, and the IP address they see is yours.
- Everything the AI reads is sent to whoever runs the AI, including site names, pages and any passwords found during a test. An AI on your PC keeps it there. With your own key, that is the service you chose. With a key from the person who told you about DuckyProbe, that is their PC, and it is stored there. Use test accounts, not real passwords.
- One run may not find everything. Zero findings does not mean you are safe. It means: run it again.

## Source and licence

DuckyProbe is a modified version (2026) of [ARTEX v0.7.2](https://github.com/BaaRai/ARTEX) by Autumn-27, BaaRai and contributors, under [AGPL-3.0](LICENSE). The full source is in `source/duckyprobe-src.zip`, and its README lists what was changed.

Copyright (C) 2026 BananaSpaGetti for the parts added or changed for DuckyProbe. **You may use, change and share it, but not pass it off as your own.** [NOTICE](NOTICE) says how: keep the credit to BananaSpaGetti and to ARTEX, say what you changed and when, and give your version its own name and logo.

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
| `DuckyProbe.exe` | The app, on the release page |
| `app/` | The source of the app |
| `duckyprobe.ps1`, `1-start.cmd` to `5-update.cmd` | The older way to start it, without the app |
| `compose.yml`, `box/` | The Docker box and its network rules |
| `lab/` | The practice shop |
| `source/` | Full source code and its checksum |

DuckyProbe: an AI that looks for security weaknesses in your own website

There is now an app that does all of this in one window: DuckyProbe.exe on the release page. This folder is the older way.

How it works
- The program runs on your PC and tests from your connection.
- The thinking part (the AI model) runs on your own PC, at an online service you choose with your own key, or on the PC of the person who gave you a key.

You need
- Windows 10/11 and Docker Desktop
- About 10 GB of free disk space (25 GB if it has to build the program from source)
- An AI: one on your PC, an online one with your own key, or a key from the person who told you about DuckyProbe

How to use it
1. Unzip, then double-click 1-start.cmd
   The first run downloads about 3 GB and unpacks it. If the download is not possible, it builds the program from source, which takes 15-40 minutes. Then choose your own password and paste your API key.
2. Double-click 2-test.cmd and enter the link of the site.
   First try: just press Enter to test a practice shop on your own PC.
3. See the results at http://127.0.0.1:8790 (sign in with your password)
4. To stop: 3-stop.cmd
   To change the AI or its key: 4-key.cmd
5. When there is a new version, 1-start.cmd asks whether to install it. Your tests and findings stay.
   To switch automatic updates on or off: 5-update.cmd
   By hand: unzip the new version over this folder, then double-click 1-start.cmd.

Which AI
The first start asks for one API key and finds out by itself which service it is for. No key? Press Enter to use an AI on your PC. 4-key.cmd changes it later.
- An AI on your PC: Ollama, LM Studio, llama-server, or another server that works like OpenAI. Start it first. You type its port, the context size and the model. What the AI reads stays on your PC. It needs a strong graphics card, a model that can use tools, and a context of at least 64K tokens, better 128K. Ollama uses much less on most PCs: raise the context length in its settings.
- An online AI, with your own key: OpenRouter, OpenAI, Anthropic, Google Gemini, or another service that works like OpenAI. You type the key and the model name. What the AI reads goes to that service, and nothing goes to the maker of DuckyProbe. The service may charge you: one test can send many requests, so set a spending limit there first if you can. Pick a model that can use tools and can read at least 128K tokens at once.
- A key from the person who told you about DuckyProbe: you type only the key. What the AI reads goes to that person's PC and is stored there.
- Anthropic, OpenAI and Google may refuse or stop security testing, even on your own site. README.md says more. Check the rules of the service you pick.

Before you use it
- Only test your own site, or one whose owner has given you written permission. Attacking other people's sites is illegal, and the IP address they see is yours.
- Everything the AI reads is sent to whoever runs the AI, including site names, pages and any passwords found during a test. An AI on your PC keeps it there. With your own key, that is the service you chose. With a key from someone else, that is their PC, and it is stored there.
- Use test accounts, not real passwords.
- The scope of a test is the whole host name: every port and all its subdomains.
- The web page may list approvals as "pending". You do not have to click them: the command was refused and the test went on. Approve only addresses that belong to your own site.
- Sites on your home network cannot be tested, only sites that are open on the internet, and the practice shop.
- With a key from someone else: if their PC is off, the AI does not answer.
- If another program uses port 8790: create port.txt in this folder with another number, for example 8795.
- To uninstall: open PowerShell in this folder, run docker compose down -v --rmi all, then delete this folder. Docker's build cache may remain.

Source: a modified version (2026) of ARTEX v0.7.2 by Autumn-27, BaaRai and contributors (AGPL-3.0). The full source code is in the source folder.

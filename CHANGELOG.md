# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.14.0](https://github.com/dongdong306/hailux/compare/v0.13.1...v0.14.0) (2026-12-18)


### Improvements

* **commands:** share the slash command table and prompt expansion across TUI and Web ([7303fac](https://github.com/dongdong306/hailux/commit/7303facdbb7f425f9e8785b628f0dd53b5201f77))
* **compaction:** keep recent rounds verbatim and summarize only the older context ([5ea5280](https://github.com/dongdong306/hailux/commit/5ea52809c6cb43db2b172cc93f3bb182d94af6b3))
* **skills:** reference skills explicitly with [@skill](https://github.com/skill): mentions ([270da1c](https://github.com/dongdong306/hailux/commit/270da1cbd9420cf4df7cbfda6b48dc47c866190e))
* **tui:** highlight image placeholders and renumber them in text order ([526c820](https://github.com/dongdong306/hailux/commit/526c820a722307830dec660a94028d37d5a058fa))
* **tui:** show sending state for queued and pending interjection messages ([dee49cb](https://github.com/dongdong306/hailux/commit/dee49cbc9f8b041f9f4eefff182e46c206c16a95))


### Documentation

* move behavior details from AGENTS.md into module docs ([7e501e6](https://github.com/dongdong306/hailux/commit/7e501e6a6ea7a68162204ab4dec2019d01536824))

## [0.13.1](https://github.com/dongdong306/hailux/compare/v0.13.0...v0.13.1) (2026-11-26)


### Bugfixes

* **permission:** silence dead_code for PowerShell dialect on unix builds ([9515bfa](https://github.com/dongdong306/hailux/commit/9515bfa08015e1527bf0df3254a1f29b7c7d348b))


### CI

* gate release workflow on CI success via workflow_run ([b2f26a9](https://github.com/dongdong306/hailux/commit/b2f26a94a32faceaf72a1b11a474a175345a2803))

## [0.13.0](https://github.com/dongdong306/hailux/compare/v0.12.0...v0.13.0) (2026-11-26)


### Improvements

* **agent:** surface stream failures as system-reminder on the next turn ([3db2ac5](https://github.com/dongdong306/hailux/commit/3db2ac5c8440f6dd532b85a0adc8c9372f3ec37e))
* **config:** discover models via /models and drive the table from user picks ([242d16c](https://github.com/dongdong306/hailux/commit/242d16c3f2ea579a9177e5742bb8302ffa067b3c))
* **interject:** queue and inject user messages mid-run ([63f9b49](https://github.com/dongdong306/hailux/commit/63f9b49afb06e3e59d06d300ad4fc991832a7395))
* **mention:** persist @ file mentions as message metadata with atomic rendering ([6470f99](https://github.com/dongdong306/hailux/commit/6470f9919fc2aea03274016571447f0d81c3aecf))
* **plan:** persist plan-mode reminders in message context ([f3086b7](https://github.com/dongdong306/hailux/commit/f3086b77448331902f95a2bee666dee7ad12f4d7))
* **prompt:** prefer better approaches over imitating flawed code ([22cb0e6](https://github.com/dongdong306/hailux/commit/22cb0e64101d64dd2db8ec2ced29646a52753ad6))
* **question:** mark user-typed answers with [Custom input] prefix ([d125270](https://github.com/dongdong306/hailux/commit/d12527080382d6ea263e1edfa123242d543cb4a7))
* **question:** replace modal dialog with an input-slot question panel ([021a01a](https://github.com/dongdong306/hailux/commit/021a01a4545f648d98f75b177783d99336c000c9))
* **session:** generate LLM titles for new sessions ([7a4adb1](https://github.com/dongdong306/hailux/commit/7a4adb1e79a8b0209ee09138947eb773f3de23ba))
* **web:** decouple run lifecycle from SSE connections ([08b3e43](https://github.com/dongdong306/hailux/commit/08b3e436d1bf9f68d0b0bce11a4b3a62946206b0))
* **web:** show context usage percentage next to the header ring ([4c05f6a](https://github.com/dongdong306/hailux/commit/4c05f6a8f27ed64d412c2952b144661a09f1cb79))


### Bugfixes

* **shell:** respect shell dialect and script vars in path scanning ([937e7e9](https://github.com/dongdong306/hailux/commit/937e7e96d4d85e23c67a114dab03fad7459a6660))
* **shell:** strip ANSI escape sequences from command output ([da0849e](https://github.com/dongdong306/hailux/commit/da0849e724ed79829ccb980a84d55f77f877755a))
* **tui:** bracket frames in DEC 2026 synchronized output ([8378f57](https://github.com/dongdong306/hailux/commit/8378f57b5b5cd104a8d457432525407347b68970))
* **web:** rework scroll-to-bottom button visibility and centering ([edea759](https://github.com/dongdong306/hailux/commit/edea75940c2e162f6a3a641ef2c2c91d375ee997))
* **web:** sync effective session id via SessionStarted event ([56f3b9f](https://github.com/dongdong306/hailux/commit/56f3b9f5c9881385444e632d6aa03729aafd49d5))


### Refactor

* rename bash/ask modules to shell/question ([957a54d](https://github.com/dongdong306/hailux/commit/957a54dc5271235260bdccde33493eb53376a93a))
* **tui:** drop redundant drawn caret in question custom input ([41107e2](https://github.com/dongdong306/hailux/commit/41107e281b81ec36d00eaa4e3510ada9b9c86d10))
* **tui:** replace fake cursor with native terminal cursor ([922ea2f](https://github.com/dongdong306/hailux/commit/922ea2fbcc4ef720800ea7e567c5404600824beb))
* update bash/ask references and translate comments to English ([f245a44](https://github.com/dongdong306/hailux/commit/f245a44fa7ea2f20e6604fd8f37477cba2891c8a))


### Documentation

* refresh AGENTS.md to match current codebase ([8072d34](https://github.com/dongdong306/hailux/commit/8072d34fae21c935a06cd1fe853ac0267c5e121a))
* reposition hailux as a general-purpose AI agent ([49ec365](https://github.com/dongdong306/hailux/commit/49ec365258a9ab30c9427449539d73d86d2e3ef8))

## [0.12.0](https://github.com/dongdong306/hailux/compare/v0.11.0...v0.12.0) (2026-11-10)


### Improvements

* **agent:** add reasoning effort control with per-provider gating ([ca26472](https://github.com/dongdong306/hailux/commit/ca264721f70b9f116745f3041c2dc9b5fb48ffb3))
* **share:** export sessions as self-contained HTML share files ([7945700](https://github.com/dongdong306/hailux/commit/794570035cd8e4631414048a712867c0b3d96600))


### Bugfixes

* **agent:** sanitize dangling tool calls left by interrupted sessions ([6a929bc](https://github.com/dongdong306/hailux/commit/6a929bcfcad2193195fe3d35b93fc21f435a9d15))


### Refactor

* **web:** unify model and effort switching into a single anchored menu ([25c5491](https://github.com/dongdong306/hailux/commit/25c549180c1d9f6a113d5609fb9695a077456441))

## [0.11.0](https://github.com/dongdong306/hailux/compare/v0.10.1...v0.11.0) (2026-10-25)


### Improvements

* **agent:** auto-retry transient LLM request errors ([973e60b](https://github.com/dongdong306/hailux/commit/973e60b788ff50a14ba3a7b609ebbd327afa6b49))
* **agent:** tag tool-image synthetic messages with source tool ([eff83bd](https://github.com/dongdong306/hailux/commit/eff83bdabe5c647de7ab25fe8920a094f36e769d))
* **permission:** gate grep access to env-type files ([b992b97](https://github.com/dongdong306/hailux/commit/b992b975f4c7c38f07d853650b73d4bd528056cf))
* **permission:** persist YOLO mode to config.toml ([9ba7154](https://github.com/dongdong306/hailux/commit/9ba71543db920d6739a3a0d6f40abacbe8842590))


### Bugfixes

* **agent:** align retry edge cases after review ([632336c](https://github.com/dongdong306/hailux/commit/632336c03ac99fa4e4988b6850710e151f0268e1))
* **tools:** match glob patterns relative to the search root ([29ac492](https://github.com/dongdong306/hailux/commit/29ac492107356ae664b24267f9f65940e25adbcc))
* **tui:** replace Terminal::clear with resize to avoid Linux crash ([3787395](https://github.com/dongdong306/hailux/commit/37873950a6ee4923548f781743a3a948fd5decfc))


### Refactor

* split oversized modules into per-domain submodules ([2b3b14e](https://github.com/dongdong306/hailux/commit/2b3b14e9180ecca2221d652f0df5b4cda21b5eb8))

## [0.10.1](https://github.com/dongdong306/hailux/compare/v0.10.0...v0.10.1) (2026-10-14)


### Bugfixes

* **permission:** evaluate bash command rules before external-directory gate ([f0ee923](https://github.com/dongdong306/hailux/commit/f0ee92319382394f4c50387d6d90c611223da6be))
* **tools:** resolve tool paths against session work_dir, not process cwd ([4f74621](https://github.com/dongdong306/hailux/commit/4f74621a5de51137fc740aa759469ff25bfa2f3c))
* **tui:** match English tool output for edit/write done summary ([7bbb3f3](https://github.com/dongdong306/hailux/commit/7bbb3f395f1b0a738356d26a321ad9a7f90bb5b7))
* **web:** require nested skill path to prevent deleting skills root ([4c58eed](https://github.com/dongdong306/hailux/commit/4c58eed5f03fb9589bf2aca4900a44f6e914ea8e))
* **windows:** isolate bash shell in hidden console to protect TUI ([584ff2c](https://github.com/dongdong306/hailux/commit/584ff2cd91fbb979268a3e06af52a0395aa7f976))


### Performance

* **grep:** stop traversal at match cap and move walk to blocking pool ([84170fa](https://github.com/dongdong306/hailux/commit/84170fa178b19056bbda8beb1f32f4da6115eb40))


### CI

* build Linux release binaries with musl for glibc independence ([6e030da](https://github.com/dongdong306/hailux/commit/6e030dab065ecdc5ccaa66548ea3c3f3b41e6ba6))

## [0.10.0](https://github.com/dongdong306/hailux/compare/v0.9.0...v0.10.0) (2026-09-07)


### Improvements

* add image attachment input across TUI and Web ([5a055ce](https://github.com/dongdong306/hailux/commit/5a055cef9136e4d367f8f491e95967bf04310234))
* **web:** auto-fallback port binding and running-instance detection ([eb45c51](https://github.com/dongdong306/hailux/commit/eb45c5163d48afc232036cb1b50c996e734faac8))


### Bugfixes

* **tui:** make image path paste test platform-aware for unix ([f730655](https://github.com/dongdong306/hailux/commit/f730655778da31c9bfa7e767f8a5269e33702431))
* **tui:** move platform-specific crossterm imports into cfg blocks ([4234e2b](https://github.com/dongdong306/hailux/commit/4234e2bcb9c1d5e973644941b035c7c195d15a68))
* **ui:** keep permission dialog within screen height for long descriptions ([d5e2077](https://github.com/dongdong306/hailux/commit/d5e2077b567df3a53c90185157e7256fe15c3585))
* **usage:** track per-message model for accurate usage attribution ([439e42a](https://github.com/dongdong306/hailux/commit/439e42ab7c30c6bca8198aece294204491e2e9b0))

## [0.9.0](https://github.com/dongdong306/hailux/compare/v0.8.1...v0.9.0) (2026-08-24)


### Improvements

* add token usage statistics for TUI and Web ([473e269](https://github.com/dongdong306/hailux/commit/473e26932a4abd080230205f9325974da4c66681))
* support concurrent subagents in task tool ([b56a0d5](https://github.com/dongdong306/hailux/commit/b56a0d5ad7da579f914e6ced1fdcbc827cc5f1da))
* **web:** add model provider management in settings view ([f5ed97a](https://github.com/dongdong306/hailux/commit/f5ed97ac90202fefd5be804ddef8eea26d7f421b))
* **web:** add turn navigation rail on chat thread right edge ([0754b48](https://github.com/dongdong306/hailux/commit/0754b485beb8aace3a752805165247a8623ea6fe))
* **web:** align compaction flow with TUI behavior ([42e4799](https://github.com/dongdong306/hailux/commit/42e47996ae76e7924e394e637f0a04d46819e560))
* **web:** make yolo/plan mode server-level global state ([5c1e64f](https://github.com/dongdong306/hailux/commit/5c1e64ff97a52f6d9695db373cdbd0b742b0c6e0))
* **web:** per-turn context usage and refined tool call titles ([f5eff2a](https://github.com/dongdong306/hailux/commit/f5eff2aa7de1549fe17711587cfd3e2fbfd66f56))


### Bugfixes

* **bash:** force bidirectional UTF-8 for Windows shell commands ([2c765fa](https://github.com/dongdong306/hailux/commit/2c765fa1daa96f2c60cf46ca6beddb9871c57baf))


### Performance

* **prompts:** slim down system and tool prompts to reduce token usage ([fcc10aa](https://github.com/dongdong306/hailux/commit/fcc10aa629d905e54b7a0f16dad24ce3adc038b4))


### Documentation

* update READMEs and align AGENTS.md architecture notes with code ([31e2cb2](https://github.com/dongdong306/hailux/commit/31e2cb2685b66a5d036afb6550c800706da7fbb6))

## [0.8.1](https://github.com/dongdong306/hailux/compare/v0.8.0...v0.8.1) (2026-08-18)


### Bugfixes

* **bash:** return on process exit instead of waiting for pipe EOF ([999a0d1](https://github.com/dongdong306/hailux/commit/999a0d1ebee766d04ac80b3d2fb7f2a721610e6e))
* **session:** clear stale in-memory agent context on session create/switch/delete ([87aef17](https://github.com/dongdong306/hailux/commit/87aef17d89e6caba31335e08e7c929a70817a1d4))

## [0.8.0](https://github.com/dongdong306/hailux/compare/v0.7.0...v0.8.0) (2026-08-16)


### Improvements

* add GLM-5.3 model to Zhipu provider ([cba6236](https://github.com/dongdong306/hailux/commit/cba6236d699901111ca5c956a168875975cfa86d))
* add Web UI mode with shared core event architecture ([0d951dd](https://github.com/dongdong306/hailux/commit/0d951dd2dc0a37eaee7ec69710470fddc01b8232))
* enhance ask_user experience in web UI and align TUI behavior ([7ced47c](https://github.com/dongdong306/hailux/commit/7ced47c7e571c0b43dc98d0354ea13a63394ec31))
* group consecutive tool calls and render todo_write as todo card in web UI ([1cd48c1](https://github.com/dongdong306/hailux/commit/1cd48c18222963680e0b5edc2ce7fe9c660a1412))
* list skill directory files in skill tool output ([3b19d1f](https://github.com/dongdong306/hailux/commit/3b19d1f929377f9184d00817b5d118a0ee753e5d))
* show "Load skill" title for skill tool calls in web UI ([2a077a7](https://github.com/dongdong306/hailux/commit/2a077a7bc8497b5d7d56e56d38be54d703726cc1))


### Bugfixes

* **ci:** build web frontend before release binaries ([c711cea](https://github.com/dongdong306/hailux/commit/c711ceab68061d15d3cea99fbf5cc45e99242248))
* correct tool result summary parsing to match actual output ([f9d06ae](https://github.com/dongdong306/hailux/commit/f9d06ae684c5174ca91a2fc1cde9cfeced7dfe7a))
* gate OnceLock import behind windows cfg to fix linux clippy ([6458aad](https://github.com/dongdong306/hailux/commit/6458aad15627dfa783d93e0e871bb6951587a1e2))
* merge predefined models into configured providers' model list ([bffaa4e](https://github.com/dongdong306/hailux/commit/bffaa4eaadfccb42756db688f961662659487350))
* resolve mojibake in bash tool output on Chinese Windows ([bcc8536](https://github.com/dongdong306/hailux/commit/bcc8536e671ba3cca366510d4e75dfe89e70f8cb))
* **web:** reuse empty latest session instead of always creating a new one ([d1ddc8f](https://github.com/dongdong306/hailux/commit/d1ddc8f2d366f4ef7ed4336b81c686d4d348d4f6))


### Performance

* precompute diff hunks for edit/write display data ([5447a5a](https://github.com/dongdong306/hailux/commit/5447a5a774f22d251b547309bd43737011cb7a23))


### Refactor

* remove redundant plan mode badge in web chat input ([6565cbe](https://github.com/dongdong306/hailux/commit/6565cbe6bd50685805f9786bd09f05ea24ff8214))


### Documentation

* add English README and move Chinese to README.zh-CN.md ([432c615](https://github.com/dongdong306/hailux/commit/432c6151dd06c16cbe8cb146bcf093a5529ee6f9))
* update AGENTS.md to reflect web UI architecture and current workflows ([e0c4cea](https://github.com/dongdong306/hailux/commit/e0c4cea4b9633b202521d59101e3375f2f12f327))

## [0.7.0](https://github.com/dongdong306/hailux/compare/v0.6.0...v0.7.0) (2026-08-13)


### Improvements

* add --resume flag to restore latest session on startup ([852b0f7](https://github.com/dongdong306/hailux/commit/852b0f7300d1b54c756aca40e842d51872eeb317))
* add self-update via GitHub releases with SHA256 verification ([dcde994](https://github.com/dongdong306/hailux/commit/dcde9944353601b24491cf975f7137bf9f9b101b))


### Bugfixes

* keep scroll position stable when new content is appended during manual scroll ([d9b9ec5](https://github.com/dongdong306/hailux/commit/d9b9ec588a724a6dacdc3b7347a1d3bfd99653d9))


### Refactor

* remove dead code and unused metadata fields across codebase ([1f4949f](https://github.com/dongdong306/hailux/commit/1f4949f124321ef66106eaf50ae4111587f5ddde))
* simplify paste detection and batch input events for smoother rendering ([5d8fbf9](https://github.com/dongdong306/hailux/commit/5d8fbf910ff93b65bb482e01c5a258a172c8739f))

## [0.6.0](https://github.com/dongdong306/hailux/compare/v0.5.0...v0.6.0) (2026-08-08)


### Improvements

* show compact duration and update token usage after context compaction ([78ec625](https://github.com/dongdong306/hailux/commit/78ec625de26727334368ac57b09f1e93d0e20669))
* support [@folder](https://github.com/folder) mentions in path picker with lazy cache ([cc89118](https://github.com/dongdong306/hailux/commit/cc891180e939b8868c98c000bb548fa4bf05ad59))
* truncate oversized bash output and glob results ([a8748f0](https://github.com/dongdong306/hailux/commit/a8748f0ee3b312b4e5530a519acac3db82b0763a))


### Refactor

* extract ancestor AGENTS.md discovery into dedicated function ([33cd9d6](https://github.com/dongdong306/hailux/commit/33cd9d6df70321e44050d7fe4c0fb2d96427bed1))
* remove mutex wrapping in streaming loop and tidy constants ([49f0218](https://github.com/dongdong306/hailux/commit/49f0218ef441992e8280cbe1a9079c2ce9bc49e0))
* stop persisting system prompt to database, inject at runtime ([d2f3f51](https://github.com/dongdong306/hailux/commit/d2f3f51814301525e57b8c00607fef3c21b40c05))

## [0.5.0](https://github.com/dongdong306/hailux/compare/v0.4.0...v0.5.0) (2026-08-05)


### Improvements

* add configurable permission system with YOLO mode ([5bb8d59](https://github.com/dongdong306/hailux/commit/5bb8d59472150cbc8a377b5f019fa0a018fbdfbb))
* enforce read-only bash commands in plan mode ([cc69fc7](https://github.com/dongdong306/hailux/commit/cc69fc7eeb255c44689b7b6a752f98dbe5de99df))


### Bugfixes

* exclude popup wait time from response timing stats ([9e1a7e9](https://github.com/dongdong306/hailux/commit/9e1a7e924bb57f6829d4ade59cbd1855ad5297fc))
* resolve Windows short-name path mismatch in permission tests ([e305e35](https://github.com/dongdong306/hailux/commit/e305e35ac9c24ac48a597a3a0c96c71f3090845b))


### Refactor

* broaden system prompt scope and add confirm-before-act workflow ([8ce04a5](https://github.com/dongdong306/hailux/commit/8ce04a585afccb50b65dbae3adeb654951d6bbb1))

## [0.4.0](https://github.com/dongdong306/hailux/compare/v0.3.0...v0.4.0) (2026-08-02)


### Improvements

* add CLI non-interactive mode and modularize app.rs ([8127c6c](https://github.com/dongdong306/hailux/commit/8127c6c1d01eed2aa9191b62cefee5b5a667f7b5))


### Bugfixes

* gate edit/write/bash tools in plan mode ([8fc8f26](https://github.com/dongdong306/hailux/commit/8fc8f26814c71d13dcd7d1dbaaeab6a1e33ea2d9))
* pin release-please manifest to current version 0.3.0 ([abcf1b8](https://github.com/dongdong306/hailux/commit/abcf1b8412d5392578f78279b7d45298bb5fabdc))


### Performance

* store messages as Vec&lt;Arc&lt;Message&gt;&gt; to eliminate deep copies ([0f66037](https://github.com/dongdong306/hailux/commit/0f66037fd1d3d5c7410db272c8026d0a37eec62c))


### CI

* enable manifest-based release-please config ([8b8290b](https://github.com/dongdong306/hailux/commit/8b8290b5a9ca999ccea1a446afe2a756e57234a9))


### Refactor

* allow bash in plan mode and strengthen tool-guidance prompts ([5703c8e](https://github.com/dongdong306/hailux/commit/5703c8e00a8c848823ad0a9d9c56cbda851c7981))
* extract cancellation poll interval into named constant ([8ef8293](https://github.com/dongdong306/hailux/commit/8ef82935e9d1c76e155488a5098164decab38153))
* make tool execution fully async and drop sync execute path ([c9b7c02](https://github.com/dongdong306/hailux/commit/c9b7c02fb1ea937103219f9937cf41aa109b7924))
* redesign TUI input box with rounded border and update message styling ([9725130](https://github.com/dongdong306/hailux/commit/9725130e7e46f3d7779bd631d63cd68d5abe2d0b))
* switch to sqlx versioned migrations and update docs ([6673b96](https://github.com/dongdong306/hailux/commit/6673b96f747851e580ac8fe7447ba8f37d56b120))


### Documentation

* document release-please manifest workflow ([474246e](https://github.com/dongdong306/hailux/commit/474246e2596a65fcab4478009baba2736ffd60a1))

## [0.3.0](https://github.com/dongdong306/hailux/compare/v0.2.0...v0.3.0) (2026-08-01)


### Features

* TUI redesign, /init command, and visual enhancements ([1860eac](https://github.com/dongdong306/hailux/commit/1860eacde76c396d93a8132a44ac49d504c8539f))
* TUI redesign, /init command, and visual enhancements ([#8](https://github.com/dongdong306/hailux/issues/8)) ([1860eac](https://github.com/dongdong306/hailux/commit/1860eacde76c396d93a8132a44ac49d504c8539f))

## [0.2.0](https://github.com/dongdong306/hailux/compare/v0.1.1...v0.2.0) (2026-07-30)


### Features

* 实现上下文压缩功能，支持自动/手动压缩对话历史 ([#5](https://github.com/dongdong306/hailux/issues/5)) ([e97e433](https://github.com/dongdong306/hailux/commit/e97e4336d59ec7e7d12a988b1f2f65157d1ec9a4))
* 自定义 changelog 格式化，按 Improvements/Bugfixes 等分类生成 release notes ([bb758bd](https://github.com/dongdong306/hailux/commit/bb758bdd04166602a478d16b39da1e0830e2dcaa))

## [0.1.1](https://github.com/dongdong306/hailux/compare/v0.1.0...v0.1.1) (2026-07-28)


### Bug Fixes

* 修正 AGENTS.md 中 agents_md.rs 的模块名拼写 ([0e14735](https://github.com/dongdong306/hailux/commit/0e147351d66bddd4a1df7b0f2aa06a17f0ebcc59))

## [0.1.0](https://github.com/dongdong306/hailux/releases/tag/v0.1.0) (2026-07-28)

### Added

- 流式对话，支持 DeepSeek 推理过程（reasoning_content）展示
- 内置工具：文件读写、搜索、Bash 执行、网页获取、任务列表、子代理等
- MCP 协议支持（stdio + http 传输）
- 技能系统（SKILL.md，支持全局与项目级）
- 规划模式（只读模式）
- 子代理任务面板
- 会话管理与历史持久化（SQLite）
- 多模型支持（DeepSeek、智谱 AI 及自定义提供商）
- 终端 Markdown 渲染与语法高亮
- 文件提及（@路径）
- 斜杠命令（/sessions、/new、/models、/skills、/mcp、/tasks、/plan、/exit）

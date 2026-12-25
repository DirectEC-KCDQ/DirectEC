# 15. Big Picture without Windows

Date: 2026-12-25. Status: accepted.

## Context

Big Picture opened in the client of Steam for Windows, under Wine and FEX: 17 to 20 seconds before the
first picture on the phone of the owner, no battery, no network, no way back to DirectEC, and games
started by the client without the settings chosen in DirectEC. Yet the pages of Big Picture are web
pages, and Android has a web view.

## Decision

- The phone downloads the pages from the servers of Valve and draws them itself. They are not changed,
  not in the application and not on GitHub: DirectEC only holds their fingerprints. A new version is
  accepted after it was tried.
- `big-picture` answers in Rust what the pages ask the client: settings, battery, network, controllers,
  games and downloads. What does not exist is said to be missing, and the pages hide it.
- One connection to Steam, with the sign-in already made in DirectEC. The authorisation stays in the
  core: the pages never see it. The sites of Valve receive a cookie of a day, which their pages cannot read.
- Nothing listens on the network of the phone. The pages speak through a channel that only they can reach.
- A game started there is started by DirectEC, with its own settings. The pages sleep meanwhile, the
  connection rests, and they leave their memory if the phone lacks it.
- The client for Windows stays. The player chooses it in « Plateformes », and it is offered if the
  pages do not open.

## Consequences

- It is not a public interface of Valve: it may change. The version of the pages is therefore fixed.
- The controller is recognized, but Steam Input is not there: its profiles do nothing in the games.
  The buttons are exchanged in the side bar.
- Voice, Remote Play, recordings and the Workshop need the client for Windows.
- The first opening downloads 52 MB. Without network, it only works once it did with one.

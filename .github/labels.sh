#!/usr/bin/env bash
# Creates the labels this project uses, or brings them up to date. Needs the GitHub command
# line tool, signed in as someone who may edit the repository.
set -euo pipefail

label() {
  gh label create "$1" --repo umutkocak/copyard --color "$2" --description "$3" --force
}

label "bug" d73a4a "Something does not work the way it should"
label "idea" a2eeef "Something Copyard should do, or do better"
label "documentation" 0075ca "Only text changes"
label "dependencies" 0366d6 "Updates a crate or an action"
label "good first issue" 7057ff "Small, and described well enough to start with"
label "help wanted" 008672 "Nobody is working on this and help is welcome"
label "needs answer" fbca04 "Waiting for the person who opened it"
label "windows" c5def5 "Only happens on Windows"
label "macos" c5def5 "Only happens on macOS"
label "linux" c5def5 "Only happens on Linux"

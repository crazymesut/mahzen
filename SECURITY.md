# Security Policy

## Supported versions

Only the latest release of Mahzen receives security fixes. Mahzen updates itself, so please make sure you are on the newest version before reporting a problem.

## Reporting a vulnerability

Please do not report security problems in a public issue, discussion or pull request.

Report them privately through GitHub instead: open the [Security tab](https://github.com/crazymesut/mahzen/security) of the repository and choose **Report a vulnerability**. Only the maintainer can see the report.

Please include:

- the affected Mahzen version and your system,
- a description of the problem and its impact,
- steps to reproduce it, or a proof of concept.

You can expect a first reply within a week. Once the problem is confirmed, a fix is released as soon as possible and the advisory is published with credit to you, unless you would rather stay anonymous.

## Scope

Mahzen talks to the local Docker engine through its socket and has the same access to it as the user running it. Problems that need an attacker to already control the Docker engine or the user's account are usually out of scope. Examples of what is in scope:

- the app running commands or opening files it should not,
- a malicious container, image or log output affecting the app or the system through Mahzen,
- the updater accepting an update that is not signed with the project's key.

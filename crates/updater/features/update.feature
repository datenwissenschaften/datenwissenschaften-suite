# Checked by hand against a local update server (see the suite README, "Updates"); there is no
# automated runner for an installed app yet.
Feature: Quiet self-update
  Kami and Sumi update themselves from the suite's latest GitHub release without interrupting work.

  Scenario: A newer release is installed when the app exits
    Given the installed app is older than the latest release
    When the user starts the app, works, and closes its last window
    Then the newer version is installed silently
    And the next start runs the newer version with the same settings

  Scenario: No update, no change
    Given the installed app is the latest release
    When the user starts and closes the app
    Then nothing is downloaded or installed

  Scenario: A tampered or unsigned update is refused
    Given the latest release's installer does not match its signature
    When the user starts and closes the app
    Then the installer is not run and the current version stays

  Scenario: Offline
    Given the update server cannot be reached
    When the user starts and closes the app
    Then the app works as usual and checks again next start

  Scenario: Builds from source never update
    Given a debug build started with make kami or make sumi
    When it exits
    Then the installed app is left as it is

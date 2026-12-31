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

  Scenario: Installed for all users, the app leaves the install to the SYSTEM task
    Given the app is installed for all users and older than the latest release
    When the user, a standard user, closes the app's last window
    Then the app starts the task "\Datenwissenschaften\Suite Update"
    And the task installs the newer version without asking for a password
    And the next start runs the newer version with the same settings

  Scenario: A per-user copy gives way to the copy for all users
    Given the app is installed per user and an administrator installs it for all users
    When the user next starts the copy for all users, or closes the per-user copy
    Then the per-user copy is uninstalled quietly and its settings stay
    And shortcuts, file types and autostart lead to the copy for all users

  Scenario: A tray app doesn't wait for someone to quit it
    Given a tray app is installed for all users and older than the latest release
    And none of its windows is open, it isn't in the middle of work and nobody has used the computer for 10 minutes
    When it finds the newer release
    Then it closes, the task installs the newer version and the app is open again without a window

  Scenario: The restart button works for an app installed for all users
    Given an app is installed for all users and says that a newer version is ready
    When the user clicks "Restart to update"
    Then it closes and the newer version opens by itself

  Scenario: An install that fails doesn't close the app again and again
    Given the task can't install the newer version
    When a tray app closed for it by itself
    Then the old version is open again after 10 minutes and doesn't close by itself for that version again

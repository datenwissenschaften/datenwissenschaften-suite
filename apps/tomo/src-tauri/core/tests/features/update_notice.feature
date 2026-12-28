Feature: Tomo says when to restart for a new version
  Tomo runs for days and installs an update only when it exits, so it shows that one is waiting.
  It never restarts by itself.

  Scenario: No newer version, no notice
    Given no update is waiting
    Then the tray menu offers no restart
    And the tray tooltip is "Tomo"

  Scenario: A downloaded update offers a restart
    Given version "3.7.0" is waiting and Tomo can install it itself
    Then the tray menu offers "Restart to update to 3.7.0"
    And the tray tooltip is "Tomo\n3.7.0 is ready: restart Tomo"
    And the notice says "Tomo 3.7.0 is ready. It installs when Tomo restarts."

  Scenario: Installed for all users, the notice asks to quit
    Given version "3.7.0" is waiting and only the SYSTEM task can install it
    Then the tray menu offers "Quit to update to 3.7.0"
    And the tray tooltip is "Tomo\n3.7.0 is ready: quit Tomo to install it"
    And the notice says "Tomo 3.7.0 is ready. Quit Tomo to install it, then open it again after a minute."

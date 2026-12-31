Feature: Tomo says when to restart for a new version
  Tomo runs for days and installs an update only when it exits, so it shows that one is waiting. It restarts by itself
  only when nobody is at the computer (see crates/updater).

  Scenario: No newer version, no notice
    Given no update is waiting
    Then the tray menu offers no restart
    And the tray tooltip is "Tomo"

  Scenario: A waiting update offers a restart
    Given version "3.7.0" is waiting
    Then the tray menu offers "Restart to update to 3.7.0"
    And the tray tooltip is "Tomo\n3.7.0 is ready: restart Tomo"
    And the notice says "Tomo 3.7.0 is ready. It installs when Tomo restarts."

Feature: Updates for all users without the admin password
  A SYSTEM task installs new signed releases of the machine-wide apps. A standard user can start it, nothing
  more: it decides from the release alone, verifies exactly the bytes it runs and never closes a running app.

  Background:
    Given the test signing key

  Scenario: Every installed app of the suite is updated, also one newer than the updater
    Given these programs are installed for all users:
      | Tomo   | Datenwissenschaften |
      | Editor | Someone else        |
      | Asa    | Datenwissenschaften |
      | Zen    | Datenwissenschaften |
      | ../Asa | Datenwissenschaften |
    Then the updater looks after "Asa, Zen, Tomo" in that order

  Scenario: A newer stable release is offered
    Given Kami 9.9.8 is installed
    When the release manifest announces Kami 9.9.9
    Then Kami 9.9.9 is offered

  Scenario: The same or an older release is not offered
    Given Kami 9.9.9 is installed
    When the release manifest announces Kami 9.9.9
    Then nothing is offered
    When the release manifest announces Kami 9.9.8
    Then nothing is offered

  Scenario: A prerelease is never offered
    Given Kami 9.9.8 is installed
    When the release manifest announces Kami 9.9.9-dev.4
    Then nothing is offered

  Scenario: A download from outside the suite's releases is refused
    Given Kami 9.9.8 is installed
    When the release manifest announces Kami 9.9.9 at "https://example.com/Kami_9.9.9_x64-setup.exe"
    Then the offer is refused

  Scenario: A broken manifest is refused
    Given Kami 9.9.8 is installed
    When the release manifest is "<html>rate limited</html>"
    Then the offer is refused

  Scenario: The signed installer is accepted
    Given Kami 9.9.8 is installed
    And the release manifest announces Kami 9.9.9
    When the download is the signed Kami 9.9.9 installer
    Then the installer is accepted

  Scenario: A tampered installer is refused
    Given Kami 9.9.8 is installed
    And the release manifest announces Kami 9.9.9
    When the download is the Kami 9.9.9 installer with one byte changed
    Then the installer is refused

  Scenario: Another app's signed installer is refused
    Given Kami 9.9.8 is installed
    And the release manifest announces Kami 9.9.9 with Tomo's installer and signature
    When the download is the signed Tomo 9.9.9 installer
    Then the installer is refused

  Scenario: An installer signed for another version is refused
    Given Kami 9.9.8 is installed
    And the release manifest announces Kami 9.9.9 with the signature made for 9.9.8
    When the download is the signed Kami 9.9.9 installer
    Then the installer is refused

  Scenario: A key other than the suite's is refused
    Given Kami 9.9.8 is installed
    And the release manifest announces Kami 9.9.9
    When the download is the signed Kami 9.9.9 installer
    Then the installer is refused with the suite's real key

  Scenario: A running app is not updated
    Given an app whose exe is running
    Then it counts as in use
    Given an app whose exe is not running
    Then it does not count as in use

  Scenario: Users may only start the task
    When the task is described for "C:\Program Files\Tomo\suite-update.exe"
    Then it runs that exe as SYSTEM, at boot and every 4 hours, one run at a time
    And signed-in users may read and start it, and only SYSTEM and administrators may change it

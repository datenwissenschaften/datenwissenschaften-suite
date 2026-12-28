Feature: Tomo starts in test mode
  While the old tools still run, every section is off until it is switched on, so two tools
  never fight over fans, audio defaults or hotkeys.

  Scenario: First start: every section is off
    Given there is no Tomo settings file
    Then the sections "shizuka, kanade, ichi, fumi" are off

  Scenario: Only the switched-on section runs
    Given the Tomo settings:
      """
      {"sections": {"ichi": true}}
      """
    Then the section "ichi" is on
    And the sections "shizuka, kanade" are off

  Scenario: An unknown key is refused and everything stays off
    Given the Tomo settings:
      """
      {"sections": {"ichi": true, "fans": true}}
      """
    Then the settings are refused with "unknown field `fans`"
    And the sections "shizuka, kanade, ichi" are off

  Scenario Outline: A settings file from before the Kumo panel left still loads, and saving drops the switch
    Given the Tomo settings:
      """
      {"sections": {"kanade": true, "<key>": true}}
      """
    Then the section "kanade" is on
    And there is no section "kumo"
    And the saved settings do not mention "kumo"

    Examples:
      | key   |
      | kumo  |
      | klaus |

  Scenario: Switches survive a save and load
    Given there is no Tomo settings file
    When I switch "kanade" on and save
    Then the section "kanade" is on after loading again

  Scenario: Shizuka's settings.json is read as the Python Shizuka wrote it
    Given the Shizuka settings:
      """
      {"mode": "quiet", "ask": false, "outputs": {"Headphones (Realtek(R) Audio)": "speaker", "X": "loud"}}
      """
    Then the Shizuka mode is "quiet"
    And questions are off
    And only "Headphones (Realtek(R) Audio)" is remembered as "speaker"

  Scenario: Unknown Shizuka values fall back like the Python Shizuka
    Given the Shizuka settings:
      """
      {"mode": "turbo"}
      """
    Then the Shizuka mode is "auto"
    And questions are on

  Scenario: Opening a window from two places at once builds it once
    Given building the window takes 300 ms
    When the hotkey and the tray open the window at the same time
    Then there is 1 window

  Scenario: Fumi only reports until moving and forwarding are switched on
    Given there is no Tomo settings file
    Then Fumi runs every 10 minutes, moving no mail and forwarding no invoices

  Scenario: Fumi's switches survive a save and load
    Given the Tomo settings:
      """
      {"sections": {"fumi": true}, "fumi": {"intervalMinutes": 15, "sortMail": true}}
      """
    Then the section "fumi" is on
    And Fumi runs every 15 minutes, moving mail and forwarding no invoices
    When I switch "fumi" on and save
    Then the section "fumi" is on after loading again

  Scenario: An interval below one minute is refused
    Given the Tomo settings:
      """
      {"fumi": {"intervalMinutes": 0}}
      """
    Then the settings are refused with "intervalMinutes"

  Scenario: Hako, the clipboard history, starts off with its caps
    Given there is no Tomo settings file
    Then the sections "hako" are off
    And Hako keeps at most 200 clips for 30 days and skips "bitwarden.exe, 1password.exe, keepass.exe, keepassxc.exe"

  Scenario: Hako needs room for at least one clip
    Given the Tomo settings:
      """
      {"hako": {"maxItems": 0}}
      """
    Then the settings are refused with "hako.maxItems must be at least 1"

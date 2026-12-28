Feature: Tomo starts in test mode
  While the old tools still run, every section is off until it is switched on, so two tools
  never fight over fans, audio defaults or hotkeys.

  Scenario: First start: every section is off
    Given there is no Tomo settings file
    Then the sections "shizuka, kanade, ichi, kumo, fumi" are off

  Scenario: Only the switched-on section runs
    Given the Tomo settings:
      """
      {"sections": {"ichi": true}}
      """
    Then the section "ichi" is on
    And the sections "shizuka, kanade, kumo" are off

  Scenario: An unknown key is refused and everything stays off
    Given the Tomo settings:
      """
      {"sections": {"ichi": true, "fans": true}}
      """
    Then the settings are refused with "unknown field `fans`"
    And the sections "shizuka, kanade, ichi, kumo" are off

  Scenario: A settings file from before Klaus was renamed to Kumo still switches the panel
    Given the Tomo settings:
      """
      {"sections": {"shizuka": true, "klaus": true}}
      """
    Then the section "kumo" is on
    And the section "shizuka" is on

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

  Scenario: The Kumo panel docks at the top, 55 % of the work area high
    Then a work area at 0, 40 sized 2560 x 1400 docks the panel at 0, 40 sized 2560 x 770

  Scenario: Opening the Kumo panel from two places at once builds one window
    Given building the Kumo panel takes 300 ms
    When the hotkey and the tray open the Kumo panel at the same time
    Then there is 1 Kumo panel window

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

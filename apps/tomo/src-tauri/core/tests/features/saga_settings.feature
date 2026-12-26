Feature: Saga's settings and how a hit opens
  Saga (探) is a section like the others, but on from the start: it replaces no old tool.
  While on, Ctrl+Alt+F opens its window.

  Scenario: First start: Saga is on and looks in Dropbox
    Given there is no Tomo settings file
    Then the section "saga" is on
    And Saga's folder for the home "C:\Users\someone" is "C:\Users\someone\Dropbox"
    And no folder is excluded from Claude

  Scenario: A settings file from before Saga switches it on
    Given the Tomo settings:
      """
      {"sections": {"kumo": true}}
      """
    Then the section "saga" is on

  Scenario: Saga can be switched off
    Given the Tomo settings:
      """
      {"sections": {"saga": false}}
      """
    Then the sections "saga" are off

  Scenario: The folder and the folders kept from Claude survive a save and load
    Given the Tomo settings:
      """
      {"sections": {"saga": true},
       "saga": {"root": "D:\\Archive", "excludeFromClaude": ["D:\\Archive\\Clients"]}}
      """
    Then the section "saga" is on
    And Saga's folder for the home "C:\Users\someone" is "D:\Archive"
    And "D:\Archive\Clients\ACME\offer.pdf" is excluded from Claude
    And "D:\Archive\clients\ACME\offer.pdf" is excluded from Claude
    And "D:\Archive\Clients2\offer.pdf" is not excluded from Claude
    And Saga's settings survive a save and load

  Scenario: A hit opens in Kami at its page
    Then opening "C:\Docs\Invoice 7.pdf" at page 3 runs Kami with "--page=3" and "C:\Docs\Invoice 7.pdf"

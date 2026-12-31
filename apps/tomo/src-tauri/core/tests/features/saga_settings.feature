Feature: Saga's settings and how a hit opens
  Saga (探) is a section like the others, but on from the start: it replaces no old tool.
  While on, Ctrl+Alt+F opens its window.

  Scenario: First start: Saga is on and looks in Dropbox
    Given there is no Tomo settings file
    Then the section "saga" is on
    And Saga's folder for the home "C:\Users\someone" is "C:\Users\someone\Dropbox"
    And no folder is excluded from Claude
    And the client folders are never indexed
    And no folder is local only

  Scenario: A settings file from before 3.4.1 gets the client folders never to index
    Given the Tomo settings:
      """
      {"sections": {"saga": true}, "saga": {"root": "", "excludeFromClaude": []}}
      """
    Then the client folders are never indexed

  Scenario: The client folders cover everything below them and nothing beside them
    The home is C:\Users\someone in these steps, so %USERPROFILE% expands to it.
    Given there is no Tomo settings file
    Then "C:\Users\someone\Dropbox\Documents\Business\Clients\ACME\offer.pdf" is never indexed
    And "c:\users\SOMEONE\dropbox\documents\business\clients\acme\offer.pdf" is never indexed
    And "C:\Users\someone\Dropbox\Documents\Business\Clients" is never indexed
    And "C:\Users\someone\Dropbox\Documents\Business\Clients-Vault\d\x.pdf" is never indexed
    And "C:\Users\someone\Dropbox\Documents\Business\Clients2\offer.pdf" is indexed
    And "C:\Users\someone\Dropbox\Documents\Business\Invoices\7.pdf" is indexed
    And "D:\Clients\ACME\offer.pdf" is never indexed

  Scenario: The client folders follow Dropbox when it moves out of the home
    Dropbox moved to C:\Dropbox and Saga's folder with it; the settings still name %USERPROFILE%\Dropbox.
    Given the Tomo settings:
      """
      {"sections": {"saga": true}, "saga": {"root": "C:\\Dropbox", "excludeFromIndex": [
        "%USERPROFILE%\\Dropbox\\Documents\\Business\\Clients",
        "%USERPROFILE%\\Dropbox\\Documents\\Business\\Clients-Vault", "D:\\Clients"]}}
      """
    Then "C:\Dropbox\Documents\Business\Clients\ACME\offer.pdf" is never indexed
    And "C:\Dropbox\Documents\Business\Clients-Vault\d\x.pdf" is never indexed
    And "C:\Users\someone\Dropbox\Documents\Business\Clients\ACME\offer.pdf" is never indexed
    And "C:\Dropbox\Documents\Business\Clients2\offer.pdf" is indexed
    And "C:\Dropbox\Documents\Business\Clients\ACME\offer.pdf" is kept from Claude
    And Saga's settings survive a save and load

  Scenario: Local-only folders are expanded and always kept from Claude
    Given the Tomo settings:
      """
      {"sections": {"saga": true}, "saga": {"localOnlyRoots": ["%USERPROFILE%\\Company", "D:\\Company"]}}
      """
    Then "C:\Users\someone\Company\Taxes\2025.pdf" is local only
    And "d:\company\insurance\policy.pdf" is local only
    And "D:\Company\insurance\policy.pdf" is kept from Claude
    And "D:\Companies\policy.pdf" is not local only
    And "D:\Clients\ACME\offer.pdf" is never indexed
    And Saga's settings survive a save and load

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
       "saga": {"root": "D:\\Archive", "excludeFromClaude": ["D:\\Archive\\Clients"],
                "excludeFromIndex": ["D:\\Archive\\Secret"]}}
      """
    Then the section "saga" is on
    And Saga's folder for the home "C:\Users\someone" is "D:\Archive"
    And "D:\Archive\Clients\ACME\offer.pdf" is excluded from Claude
    And "D:\Archive\clients\ACME\offer.pdf" is excluded from Claude
    And "D:\Archive\Clients2\offer.pdf" is not excluded from Claude
    And "D:\Archive\Secret\offer.pdf" is never indexed
    And "C:\Users\someone\Dropbox\Documents\Business\Clients\offer.pdf" is indexed
    And Saga's settings survive a save and load

  Scenario: A hit opens in Kami at its page
    Then opening "C:\Docs\Invoice 7.pdf" at page 3 runs Kami with "--page=3" and "C:\Docs\Invoice 7.pdf"

  Scenario Outline: Kami is found where it is installed
    Given Kami is installed for "<installed>"
    Then hits open in the Kami for "<opens>"

    Examples:
      | installed            | opens     |
      | all users            | all users |
      | this user            | this user |
      | all users, this user | all users |
      | nobody               | all users |

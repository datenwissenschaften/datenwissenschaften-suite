Feature: Hako keeps a private clipboard history
  Hako (箱) remembers what Martin copies so he can paste it again from a strip of cards. It keeps nothing
  Windows or Martin marks as private, stays within its caps and keeps the history sealed on disk.

  Background:
    Given Hako with at most 3 clips for 30 days
    And the apps "Bitwarden.exe, keepassxc.exe" are excluded

  Scenario: A copied text becomes a card with its type, source app and time
    When "chrome.exe" copies the text "Meeting at 14:00" at minute 0
    Then the history is "Meeting at 14:00"
    And the newest card is a "text" from "chrome.exe" copied at minute 0

  Scenario: A single web address is a link
    When "chrome.exe" copies the text " https://datenwissenschaften.com/booking " at minute 0
    Then the newest card is a "link" from "chrome.exe" copied at minute 0

  Scenario: Images and file lists are kept too
    When "SnippingTool.exe" copies an image at minute 0
    And "explorer.exe" copies the files "C:\Temp\a.pdf, C:\Temp\b.png" at minute 1
    Then the newest card is a "files" from "explorer.exe" copied at minute 1
    And the history has 2 cards

  Scenario: The same content again moves its card to the front
    When "chrome.exe" copies the text "one" at minute 0
    And "chrome.exe" copies the text "two" at minute 1
    And "code.exe" copies the text "one" at minute 2
    Then the history is "one, two"
    And the newest card is a "text" from "code.exe" copied at minute 2

  Scenario Outline: Never kept: <why>
    When <copy> at minute 0
    Then the history is empty

    Examples:
      | why                               | copy                                                                                             |
      | marked private for monitors       | "chrome.exe" copies the text "hunter2" marked "ExcludeClipboardContentFromMonitorProcessing"      |
      | marked private for the history    | "chrome.exe" copies the text "hunter2" marked "CanIncludeInClipboardHistory=0"                    |
      | marked private for old viewers    | "chrome.exe" copies the text "hunter2" marked "Clipboard Viewer Ignore"                           |
      | an excluded app in capitals       | "BITWARDEN.EXE" copies the text "correct horse"                                                  |
      | an excluded app in mixed case     | "KeePassXC.exe" copies the text "battery staple"                                                 |
      | empty text                        | "chrome.exe" copies the text "   "                                                                |

  Scenario: A clip Windows allows in its own history is kept
    When "chrome.exe" copies the text "fine" marked "CanIncludeInClipboardHistory=1" at minute 0
    Then the history is "fine"

  Scenario: Over the cap the oldest unpinned card goes
    When "chrome.exe" copies the text "a" at minute 0
    And "chrome.exe" copies the text "b" at minute 1
    And I pin "a"
    And "chrome.exe" copies the text "c" at minute 2
    And "chrome.exe" copies the text "d" at minute 3
    Then the history is "a, d, c"

  Scenario: Cards older than the age cap go, pinned ones stay
    When "chrome.exe" copies the text "old" at minute 0
    And "chrome.exe" copies the text "kept" at minute 1
    And I pin "kept"
    And "chrome.exe" copies the text "new" at day 31
    Then the history is "kept, new"

  Scenario: Typing searches text, file names and the source app
    When "chrome.exe" copies the text "Invoice 2026-12" at minute 0
    And "explorer.exe" copies the files "C:\Temp\invoice.pdf" at minute 1
    And "code.exe" copies the text "fn main() {}" at minute 2
    Then searching "invoice" finds "C:\Temp\invoice.pdf, Invoice 2026-12"
    And searching "CODE main" finds "fn main() {}"
    And searching "" finds "fn main() {}, C:\Temp\invoice.pdf, Invoice 2026-12"

  Scenario: Delete one card, clear the rest but the pinned
    When "chrome.exe" copies the text "a" at minute 0
    And "chrome.exe" copies the text "b" at minute 1
    And "chrome.exe" copies the text "c" at minute 2
    And I pin "a"
    And I delete "b"
    Then the history is "a, c"
    When I clear the history
    Then the history is "a"
    When I clear the history including pinned cards
    Then the history is empty

  Scenario: The history is sealed on disk and survives a restart
    When "chrome.exe" copies the text "secret plan" at minute 0
    And "SnippingTool.exe" copies an image at minute 1
    And Hako saves its history
    Then no file in Hako's folder contains "secret plan" or the image
    When Hako starts again
    Then the history is "an image, secret plan"
    And the image of the newest card reads back unchanged

  Scenario: A history that can't be unsealed is set aside, not lost
    Given a history file sealed for another user
    When Hako starts again
    Then the history is empty
    And the unreadable file is kept as "history.dat.bad"

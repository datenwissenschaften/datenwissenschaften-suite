Feature: Fumi reads and sorts the iCloud mailbox over IMAP
  iCloud advertises no MOVE, so Fumi copies, flags and expunges just the moved UIDs. It reads with PEEK,
  so no mail turns read, decodes encoded headers, leaves Sent, Trash, Junk and Drafts out of forwarding,
  and marks forwarded mail with the $xolo flag. A local IMAP server stands in for iCloud.

  Scenario: Without MOVE, mail is copied, flagged deleted and expunged by UID
    Given an IMAP server without MOVE whose INBOX holds:
      | from                | subject    | date                       |
      | orders@shop.example | Your order | 29-Dec-2026 09:00:00 +0000 |
      | ci@git.example      | Build      | 29-Dec-2026 09:05:00 +0000 |
    When Fumi moves every INBOX mail to "Work/Jobs" over IMAP
    Then the IMAP server got "CREATE", "UID COPY", "UID STORE", "UID EXPUNGE" in that order
    And the IMAP folder "Work/Jobs" holds 2 mails
    And the IMAP INBOX holds 0 mails

  Scenario: With MOVE, mail is moved in one command
    Given an IMAP server with MOVE whose INBOX holds:
      | from                | subject    | date                       |
      | orders@shop.example | Your order | 29-Dec-2026 09:00:00 +0000 |
    When Fumi moves every INBOX mail to "Shopping" over IMAP
    Then the IMAP server got "UID MOVE"
    And the IMAP server never got "UID EXPUNGE"
    And the IMAP folder "Shopping" holds 1 mail

  Scenario: Reading the inbox decodes headers and marks nothing as read
    Given an IMAP server without MOVE whose INBOX holds:
      | from                                     | subject                      | date                       |
      | =?utf-8?q?J=C3=BCrgen_M=C3=BCller?= <j@x.example> | =?utf-8?b?R3LDvMOfZSBhdXMgS8O2bG4=?= | 29-Dec-2026 09:00:00 +0000 |
    When Fumi reads the IMAP inbox
    Then the IMAP inbox shows "j@x.example" named "Jürgen Müller" with the subject "Grüße aus Köln"
    And no IMAP mail is marked as read

  Scenario: Only new inbox mail is read again within one session
    Given an IMAP server without MOVE whose INBOX holds:
      | from                | subject | date                       |
      | orders@shop.example | One     | 29-Dec-2026 09:00:00 +0000 |
    When Fumi reads the IMAP inbox
    And the IMAP INBOX receives a mail from "ci@git.example" with the subject "Two"
    And Fumi reads the IMAP inbox again
    Then the IMAP inbox shows only "Two"

  Scenario: Forwarding looks at every folder but Sent, Trash, Junk and Drafts, by exact time
    Given an IMAP server without MOVE whose INBOX holds:
      | from                   | subject   | date                       |
      | billing@hoster.example | Invoice 1 | 28-Dec-2026 09:00:00 +0000 |
      | billing@hoster.example | Invoice 0 | 28-Dec-2026 00:30:00 +0100 |
    And the IMAP folder "Sent Messages" with the flag "\Sent" holds a mail "Invoice 2" from 29-Dec-2026
    And the IMAP folder "Junk" holds a mail "Invoice 3" from 29-Dec-2026
    And the IMAP folder "Invoices" holds a mail "Invoice 4" from 29-Dec-2026
    When Fumi lists IMAP mail received since "2026-12-28T00:00:00Z"
    Then the IMAP candidates are "Invoice 1, Invoice 4"

  Scenario: A forwarded mail gets the $xolo flag and counts as marked afterwards
    Given an IMAP server without MOVE whose INBOX holds:
      | from                   | subject   | date                       |
      | billing@hoster.example | Invoice 1 | 29-Dec-2026 09:00:00 +0000 |
    When Fumi marks the IMAP candidate "Invoice 1"
    Then the IMAP candidate "Invoice 1" is marked

  Scenario: A PDF attachment is read from the raw mail
    Given an IMAP server without MOVE whose INBOX holds:
      | from                   | subject   | date                       | pdf           |
      | billing@hoster.example | Invoice 1 | 29-Dec-2026 09:00:00 +0000 | Invoice-1.pdf |
    When Fumi reads the content of the IMAP candidate "Invoice 1"
    Then the content has the PDF "Invoice-1.pdf"
    And no IMAP mail is marked as read

  Scenario: A refused password says how to fix it
    Given an IMAP server that refuses the password
    When Fumi connects over IMAP
    Then the IMAP error says "login failed – reload from Vaultwarden"

  Scenario: The whole mail is read, for Tsugi, without marking it as read
    Given an IMAP server without MOVE whose INBOX holds:
      | from | subject | date |
    And the IMAP folder "Invoices" holds a mail "Invoice 4" from 29-Dec-2026
    Then the IMAP candidate "Invoice 4" lies in "Invoices" and its whole mail says "Hello"
    And no IMAP mail is marked as read

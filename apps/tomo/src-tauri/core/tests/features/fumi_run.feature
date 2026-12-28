Feature: A Fumi run sorts both inboxes and forwards new invoices to Xolo
  A run sorts each mailbox's inbox, then forwards new company invoices from it. Every forward goes out
  through Fastmail, also for iCloud mail. Moving and forwarding are each a dry run until switched on.
  Fumi sends first, then logs the content's hash, then marks the original, so an invoice is never lost
  and never goes twice.

  Background:
    Given the Fumi rules:
      """
      [sorting]
      invoice_folder = "Invoices"
      invoice = '\b(invoice|rechnung|receipt)\b'
      not_invoice = '^\s*(re|aw)\s*:|reminder'
      conversation = '^\s*(re|aw|fwd?)\s*:'

      [[sorting.domains]]
      folder = "Shopping"
      match = ['shop\.example']

      [[sorting.domains]]
      folder = "Dev Tools"
      match = ['git\.example', 'hoster\.example']

      [xolo]
      inbox = "books@xolo.example"
      identity = "me@company.example"
      since = "2026-12-28"
      keyword = "$xolo"

      [[xolo.vendors]]
      name = "Hoster"
      sender = '^billing@hoster\.example$'

      [[xolo.vendors]]
      name = "Webspace"
      sender = '^team@webspace\.example$'
      subject = 'zahlung erfolgreich'
      body = true

      [[xolo.vendors]]
      name = "Music"
      sender = '^invoice@music\.example$'
      hold = "waiting for corrected invoices with company VAT ID"
      """

  Scenario: A dry run reports what it would do and changes nothing
    Given the Fastmail inbox holds:
      | from                  | subject      |
      | orders@shop.example   | Your order   |
      | ci@git.example        | Build failed |
      | friend@people.example | Hi           |
    And Fastmail has a mail from "billing@hoster.example" with the subject "Your invoice 7" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-7.pdf, Receipt-7.pdf"
    When Fumi runs with moving off and forwarding off
    Then Fastmail would move 1 to "Shopping"
    And Fastmail would move 1 to "Dev Tools"
    And 1 mail stays in the Fastmail inbox
    And Fastmail would forward "Invoice-7.pdf" from "billing@hoster.example"
    And nothing was moved, sent or marked

  Scenario: Moving on moves the inbox mail, forwarding off sends nothing
    Given the Fastmail inbox holds:
      | from                | subject    |
      | orders@shop.example | Your order |
    And Fastmail has a mail from "billing@hoster.example" with the subject "Your invoice 7" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-7.pdf"
    When Fumi runs with moving on and forwarding off
    Then Fastmail moved 1 to "Shopping"
    And Xolo receives nothing

  Scenario: A move that breaks off reports only what was moved, and the next run moves the rest
    Given the iCloud inbox holds 250 mails from "orders@shop.example"
    And the connection to iCloud breaks after 100 moved mails
    When Fumi runs with moving on and forwarding off
    Then iCloud moved 100 to "Shopping"
    And 150 mails stay in the iCloud inbox
    And the iCloud run reports the problem "Sorting stopped: the connection broke"
    When Fumi runs with moving on and forwarding off
    Then 0 mails stay in the iCloud inbox

  Scenario: An invoice goes to Xolo as its invoice PDF, then the original is marked
    Given Fastmail has a mail from "billing@hoster.example" with the subject "Your invoice 7" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-7.pdf, Receipt-7.pdf"
    When Fumi runs with moving on and forwarding on
    Then Xolo receives "Invoice from Hoster" with "Invoice-7.pdf"
    And the Fastmail mail "Your invoice 7" is marked
    And the sent-log holds 1 entry

  Scenario: A vendor whose mail is the invoice goes as the mail body
    Given Fastmail has a mail from "team@webspace.example" with the subject "Zahlung erfolgreich" received at "2026-12-29T09:00:00Z" with the PDFs ""
    When Fumi runs with moving on and forwarding on
    Then Xolo receives "Invoice from Webspace" with "mail body"

  Scenario: A vendor on hold is listed but never sent
    Given iCloud has a mail from "invoice@music.example" with the subject "Your receipt from Music" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-1.pdf"
    When Fumi runs with moving on and forwarding on
    Then iCloud lists "Your receipt from Music" as "held: waiting for corrected invoices with company VAT ID"
    And Xolo receives nothing
    And the iCloud mail "Your receipt from Music" is not marked

  Scenario: Mail from before the cutoff is never forwarded
    Given Fastmail has a mail from "billing@hoster.example" with the subject "Your invoice 6" received at "2026-12-20T09:00:00Z" with the PDFs "Invoice-6.pdf"
    When Fumi runs with moving on and forwarding on
    Then Xolo receives nothing

  Scenario: A failed submission marks nothing, and the next run tries again
    Given Fastmail has a mail from "billing@hoster.example" with the subject "Your invoice 7" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-7.pdf"
    And sending fails once
    When Fumi runs with moving on and forwarding on
    Then the Fastmail report has an error with "Your invoice 7"
    And the Fastmail mail "Your invoice 7" is not marked
    When Fumi runs with moving on and forwarding on
    Then Xolo receives "Invoice from Hoster" with "Invoice-7.pdf"
    And the Fastmail mail "Your invoice 7" is marked

  Scenario: If marking fails after sending, the run stops and the invoice is not sent again
    Given Fastmail has a mail from "billing@hoster.example" with the subject "Your invoice 7" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-7.pdf"
    And marking fails on Fastmail
    When Fumi runs with moving on and forwarding on
    Then the run stops with "Your invoice 7"
    And Xolo received 1 mail
    When Fumi runs with moving on and forwarding on
    Then Xolo received 1 mail

  Scenario: An iCloud invoice goes out through Fastmail and the iCloud original is marked
    Given iCloud has a mail from "billing@hoster.example" with the subject "Your invoice 8" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-8.pdf"
    When Fumi runs with moving on and forwarding on
    Then Xolo receives "Invoice from Hoster" with "Invoice-8.pdf"
    And the iCloud mail "Your invoice 8" is marked

  Scenario: The same PDF in both mailboxes is sent once
    Given Fastmail has a mail from "billing@hoster.example" with the subject "Your invoice 9" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-9.pdf"
    And iCloud has a mail from "billing@hoster.example" with the subject "Your invoice 9" received at "2026-12-29T10:00:00Z" with the PDFs "Invoice-9.pdf"
    When Fumi runs with moving on and forwarding on
    Then Xolo received 1 mail
    And iCloud lists "Your invoice 9" as "already sent"
    And the iCloud mail "Your invoice 9" is marked

  Scenario: A dry run notices a duplicate too
    Given Fastmail has a mail from "billing@hoster.example" with the subject "Your invoice 9" received at "2026-12-29T09:00:00Z" with the PDFs "Invoice-9.pdf"
    And iCloud has a mail from "billing@hoster.example" with the subject "Your invoice 9" received at "2026-12-29T10:00:00Z" with the PDFs "Invoice-9.pdf"
    When Fumi runs with moving off and forwarding off
    Then Fastmail lists "Your invoice 9" as "would send"
    And iCloud lists "Your invoice 9" as "already sent"
    And nothing was moved, sent or marked

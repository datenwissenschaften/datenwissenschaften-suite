Feature: Fumi sorts Fastmail and sends to Xolo over JMAP
  A local JMAP server stands in for Fastmail. A forward is a draft from the company identity to the Xolo
  inbox, submitted by EmailSubmission; only after the submission succeeds does the original get $xolo.

  Scenario: A forward uploads the PDF, submits the draft, then marks the original
    Given a JMAP server with the identity "me@company.example"
    When Fumi sends "Invoice-7.pdf" for "Hoster" to "books@xolo.example" over JMAP and marks the original
    Then the JMAP server got "upload, Email/set create, EmailSubmission/set, Email/set update" in that order
    And the JMAP draft is from "me@company.example" to "books@xolo.example" with the subject "Invoice from Hoster"
    And the JMAP draft carries the attachment "Invoice-7.pdf" as "application/pdf"

  Scenario: A refused submission leaves the original unmarked
    Given a JMAP server with the identity "me@company.example"
    And the JMAP server refuses submissions
    When Fumi sends "Invoice-7.pdf" for "Hoster" to "books@xolo.example" over JMAP and marks the original
    Then the JMAP send fails with "Could not send"
    And the JMAP server never got "Email/set update"

  Scenario: An identity that does not exist stops the forward before anything is created
    Given a JMAP server with the identity "other@company.example"
    When Fumi sends "Invoice-7.pdf" for "Hoster" to "books@xolo.example" over JMAP and marks the original
    Then the JMAP send fails with "No Fastmail identity me@company.example"
    And the JMAP server never got "Email/set create"

  Scenario: Forwarding ignores Drafts, Sent, Trash and Junk
    Given a JMAP server with the identity "me@company.example"
    And the JMAP mail "Invoice 1" is in "Inbox"
    And the JMAP mail "Invoice 2" is in "Drafts"
    And the JMAP mail "Invoice 3" is in "Sent"
    And the JMAP mail "Invoice 4" is in "Trash"
    And the JMAP mail "Invoice 5" is in "Spam"
    And the JMAP mail "Invoice 6" is in "Invoices"
    When Fumi lists JMAP mail received since "2026-12-28T00:00:00Z"
    Then the JMAP candidates are "Invoice 1, Invoice 6"

  Scenario: Moving to a nested folder creates the parent first
    Given a JMAP server with the identity "me@company.example"
    And the JMAP mail "Offer" is in "Inbox"
    When Fumi moves the JMAP inbox to "Work/Jobs"
    Then the JMAP server created the folders "Work, Jobs" in that order
    And the JMAP mail "Offer" is in the folder "Jobs"

  Scenario: A refused token says how to fix it
    Given a JMAP server that refuses the token
    When Fumi connects over JMAP
    Then the JMAP error says "login failed – reload from Vaultwarden"

  Scenario: The whole mail is read, for Tsugi
    Given a JMAP server with the identity "me@company.example"
    And the JMAP mail "Invoice 6" is in "Invoices"
    Then the JMAP candidate "Invoice 6" lies in "Invoices" and its whole mail says "Subject: Raw"

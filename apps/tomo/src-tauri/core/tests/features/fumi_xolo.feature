Feature: Fumi decides which invoices go to Xolo
  Only new company invoices go to the accountant's inbox: received on or after the cutoff, from a vendor on
  the local allow-list, with an invoice subject, not yet carrying the keyword. A mail with a PDF goes as its
  PDF; a vendor whose mail body is the invoice goes as the body. A vendor on hold is never forwarded.
  Ported from sort_mail.py's tests.

  Background:
    Given the Fumi rules:
      """
      [sorting]
      invoice_folder = "Invoices"
      invoice = '\b(invoice|rechnung|receipt)\b'
      not_invoice = '^\s*(re|aw)\s*:|minimum invoice|reminder|confirmation'
      conversation = '^\s*(re|aw|fwd?)\s*:'

      [xolo]
      inbox = "books@xolo.example"
      identity = "me@company.example"
      since = "2026-12-28"
      keyword = "$xolo"

      [[xolo.vendors]]
      name = "Hoster"
      sender = '^(noreply\.)?billing@hoster\.example$'

      [[xolo.vendors]]
      name = "Webspace"
      sender = '[@.]webspace\.example$'
      subject = 'zahlung erfolgreich|invoice'
      body = true

      [[xolo.vendors]]
      name = "Music"
      sender = '^invoice\+statements@music\.example$'
      hold = "waiting for corrected invoices with company VAT ID"
      """

  Scenario Outline: The decision for one mail
    Given a mail from "<sender>" with the subject "<subject>" received at "<received>"
    And the mail <pdf>
    And the mail <keyword>
    Then Fumi decides "<decision>"

    Examples:
      | sender                       | subject                          | received             | pdf              | keyword                 | decision        |
      | noreply.billing@hoster.example | Hoster - Invoice 0800013       | 2026-12-29T09:00:00Z | has a PDF        | has no keyword          | Hoster as pdf   |
      | team@info.webspace.example   | Zahlung erfolgreich              | 2026-12-29T09:00:00Z | has no PDF       | has no keyword          | Webspace as body |
      | noreply.billing@hoster.example | Hoster - Invoice 1             | 2026-12-29T09:00:00Z | has no PDF       | has no keyword          | nothing         |
      | invoicing@shop.example       | Your Shop invoice                | 2026-12-29T09:00:00Z | has a PDF        | has no keyword          | nothing         |
      | receipts@xolo.example        | Your Xolo receipt                | 2026-12-29T09:00:00Z | has a PDF        | has no keyword          | nothing         |
      | billing@hoster.example       | Minimum invoice amount not reached | 2026-12-29T09:00:00Z | has a PDF      | has no keyword          | nothing         |
      | billing@hoster.example       | Invoice Payment Confirmation     | 2026-12-29T09:00:00Z | has a PDF        | has no keyword          | nothing         |
      | billing@hoster.example       | Holiday tip                      | 2026-12-29T09:00:00Z | has a PDF        | has no keyword          | nothing         |
      | noreply.billing@hoster.example | Hoster - Invoice 1             | 2026-12-29T09:00:00Z | has a PDF        | has the keyword         | nothing         |
      | noreply.billing@hoster.example | Hoster - Invoice 1             | 2026-12-05T08:00:00Z | has a PDF        | has no keyword          | nothing         |
      | invoice+statements@music.example | Your receipt from Music      | 2026-12-29T09:00:00Z | has a PDF        | has no keyword          | Music on hold   |

  Scenario: An earlier cutoff reaches older mail
    Given the Xolo cutoff is "2026-12-01"
    And a mail from "noreply.billing@hoster.example" with the subject "Hoster - Invoice 1" received at "2026-12-05T08:00:00Z"
    And the mail has a PDF
    And the mail has no keyword
    Then Fumi decides "Hoster as pdf"

  Scenario Outline: Of several PDFs only the invoice goes
    Then of the PDFs "<pdfs>" Fumi sends "<sent>"

    Examples:
      | pdfs                                     | sent                          |
      | Invoice-K6EB-0001.pdf, Receipt-2047.pdf  | Invoice-K6EB-0001.pdf         |
      | Rechnung_42.pdf, AGB.pdf                 | Rechnung_42.pdf               |
      | statement.pdf                            | statement.pdf                 |
      | a.pdf, b.pdf                             | a.pdf, b.pdf                  |

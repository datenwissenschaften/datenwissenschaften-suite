Feature: Fumi sorts mail by rules from a local file
  Fumi's rules live in fumi.toml next to Tomo's settings, never in the repository. Classify checks, in
  order: an invoice subject, an Apple relay sender by name and subject, the full sender address, the sender
  domain, and last the subject, which never sorts a reply or a forward. The first match wins.

  Background:
    Given the Fumi rules:
      """
      [sorting]
      invoice_folder = "Invoices"
      invoice = '\b(invoice|\w*rechnung|receipt)\b'
      not_invoice = '^\s*(re|aw)\s*:|reminder|erinnerung|minimum invoice'
      conversation = '^\s*(re|aw|fwd?|wg)\s*:'

      [[sorting.relay]]
      folder = "Shopping"
      match = ['shopco']

      [[sorting.senders]]
      folder = "Personal"
      address = '^friend@mail\.example$'

      [[sorting.senders]]
      folder = "Finance"
      address = '^me@company\.test$'
      text = 'investment'

      [[sorting.domains]]
      folder = "Dev Tools"
      match = ['aws\.example']

      [[sorting.domains]]
      folder = "Shopping"
      match = ['example\.', 'ups\.example']

      [[sorting.subjects]]
      folder = "Travel"
      match = ['booking confirmation']

      [[sorting.subjects]]
      folder = "Notifications"
      match = ['verification code', 'verify your e-?mail']
      """

  Scenario Outline: Each mail goes to the folder of the first rule it matches
    Then mail from "<address>" named "<name>" with the subject "<subject>" goes to "<folder>"

    Examples:
      | address                                | name     | subject                           | folder        |
      | billing@hoster.test                    | Hoster   | Your invoice 123                  | Invoices      |
      | billing@hoster.test                    | Hoster   | Ihre Onlinerechnung liegt vor     | Invoices      |
      | billing@hoster.test                    | Hoster   | Erinnerung an Ihre Beitragsrechnung | none        |
      | billing@hoster.test                    | Hoster   | Minimum invoice amount not reached | none         |
      | x_at_shop@privaterelay.appleid.com     | ShopCo   | 70% off                           | Shopping      |
      | y_at_news@privaterelay.appleid.com     | Unknown  | Hello                             | none          |
      | friend@mail.example                    | Friend   | Dinner?                           | Personal      |
      | me@company.test                        | Me       | Investment update                 | Finance       |
      | me@company.test                        | Me       | Lunch                             | none          |
      | alerts@console.aws.example             | AWS      | Your bill                         | Dev Tools     |
      | orders@example.de                      | Example  | Your order shipped                | Shopping      |
      | track@mail.ups.example                 | UPS      | Out for delivery                  | Shopping      |
      | hello@shop-example.de                  | Shop     | News                              | Shopping      |
      | hi@moqups.example                      | Moqups   | News                              | none          |
      | noreply@airline.test                   | Airline  | Booking confirmation ABC123       | Travel        |
      | noreply@airline.test                   | Airline  | Re: Booking confirmation ABC123   | none          |
      | friend@gmail.test                      | Friend   | Fwd: booking confirmation         | none          |
      | noreply@service.test                   | Service  | Your verification code is 123456  | Notifications |
      | noreply@service.test                   | Service  | Please verify your email          | Notifications |

  Scenario: Every folder of the rules is listed, the invoice folder first
    Then the Fumi folders are "Invoices, Shopping, Personal, Finance, Dev Tools, Travel, Notifications"

  Scenario: A rules file with an unknown key is refused
    Given the Fumi rules:
      """
      [sorting]
      invoice_folder = "Invoices"
      invoice = 'invoice'
      not_invoice = 'reminder'
      conversation = '^re:'
      folders = ["Invoices"]
      """
    Then the Fumi rules are refused with "unknown field `folders`"

  Scenario: A pattern that is not a regex is refused with its folder
    Given the Fumi rules:
      """
      [sorting]
      invoice_folder = "Invoices"
      invoice = 'invoice'
      not_invoice = 'reminder'
      conversation = '^re:'

      [[sorting.domains]]
      folder = "Travel"
      match = ['air(line']
      """
    Then the Fumi rules are refused with "Travel"

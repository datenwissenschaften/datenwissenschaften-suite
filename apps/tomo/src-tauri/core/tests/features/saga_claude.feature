Feature: In Saga, Claude plans the search, explains the hits and answers with sources
  A local mock stands in for the Anthropic API, so no key and no network are needed.

  Background:
    Given a Saga folder with the generated PDFs:
      | file                                            | pages                                                         |
      | Business/Insurance/2025-03-14 Policy renewal.pdf | Professional indemnity renewal from Example Insurance. Premium EUR 1,240.00 |
      | Business/Insurance/2024-03-10 Policy renewal.pdf | Professional indemnity renewal from Example Insurance. Premium EUR 1,180.00 |
      | Personal/Car/Service invoice.pdf                 | Oil change and brake pads. Total EUR 380.00                   |
    And the index is updated
    And today is "2026-12-26"

  Scenario: Claude turns the question into a query
    Given Claude plans:
      """
      {"keywords": ["indemnity", "renewal"], "date_from": "2025-01-01", "date_to": "2025-12-31",
       "senders": ["Example Insurance"], "folders": ["Business"], "intent": "find"}
      """
    When I ask "the insurance renewal from last year"
    Then the first result is "2025-03-14 Policy renewal.pdf" at page 1
    And "2024-03-10 Policy renewal.pdf" is not among the results
    And Claude was asked with the model "claude-haiku-5-5" and saw "2026-12-26"

  Scenario: Claude explains each hit in one line and sees only snippets
    Given the long PDF "Business/Insurance/Terms.pdf" with 400 words about the renewal terms
    And the index is updated
    And Claude plans:
      """
      {"keywords": ["renewal"], "date_from": "", "date_to": "", "senders": [], "folders": [], "intent": "find"}
      """
    And Claude ranks the hits with the reason "Renewal notice with the premium"
    When I ask "insurance renewals"
    Then every result has the reason "Renewal notice with the premium"
    And Claude saw at most 30 words of each hit

  Scenario: Claude answers from the documents and cites file and page
    Given Claude plans:
      """
      {"keywords": ["indemnity", "premium"], "date_from": "2025-01-01", "date_to": "2025-12-31",
       "senders": [], "folders": [], "intent": "answer"}
      """
    And Claude answers "You paid EUR 1,240.00 [1]."
    When I ask "How much did I pay for PI insurance in 2025?"
    And I ask for the answer
    Then the answer streams in as "You paid EUR 1,240.00 [1]."
    And source 1 is "2025-03-14 Policy renewal.pdf" at page 1
    And the answer was asked with the model "claude-opus-5-5" as a stream

  Scenario: A follow-up question sees the earlier turn
    Given Claude plans:
      """
      {"keywords": ["renewal"], "date_from": "", "date_to": "", "senders": [], "folders": [], "intent": "find"}
      """
    And I asked "the insurance renewal" before
    When I ask "and the year before?"
    Then Claude saw "the insurance renewal"

  Scenario: Excluded folders never reach Claude
    Given the folders "Business/Insurance" are excluded from Claude
    And Claude plans:
      """
      {"keywords": ["EUR"], "date_from": "", "date_to": "", "senders": [], "folders": [], "intent": "answer"}
      """
    And Claude answers "Only the car invoice is visible [1]."
    When I ask "what did I pay"
    And I ask for the answer
    Then "2025-03-14 Policy renewal.pdf" is among the results with the reason "Not sent to Claude (excluded folder)"
    And no request to Claude contained "Policy renewal" or "1,240"
    And source 1 is "Service invoice.pdf" at page 1

  Scenario: Without a key the search runs locally
    Given Claude is not set up
    When I ask "brake pads"
    Then the first result is "Service invoice.pdf" at page 1
    And no request reached Claude

  Scenario: When Claude fails the local hits still show
    Given Claude fails with the status 500
    When I ask "brake pads"
    Then the first result is "Service invoice.pdf" at page 1
    And the note says "Claude is unavailable"

  Scenario: Claude declines to answer
    Given Claude plans:
      """
      {"keywords": ["premium"], "date_from": "", "date_to": "", "senders": [], "folders": [], "intent": "answer"}
      """
    And Claude declines to answer
    When I ask "what was the premium"
    And I ask for the answer
    Then the answer fails with "Claude declined to answer"

  Scenario: Requests carry the key only in its header
    Given Claude plans:
      """
      {"keywords": ["brake"], "date_from": "", "date_to": "", "senders": [], "folders": [], "intent": "find"}
      """
    When I ask "brake pads"
    Then every request to Claude had the headers "x-api-key" and "anthropic-version: 2026-10-21"
    And no request body contained the key

  Scenario: Claude's expansion finds a German document for an English question
    Given the generated PDF "Personal/Vertraege/Beitragsrechnung.pdf" says "Ihre Kfz-Versicherung. Jahresbeitrag 612,00 EUR."
    And the index is updated
    And Claude plans:
      """
      {"keywords": ["car", "insurance"], "synonyms": ["Kfz-Versicherung", "Autoversicherung"], "senders": [],
       "doc_types": ["Beitragsrechnung"], "date_from": "", "date_to": "", "folders": [], "intent": "find"}
      """
    When I ask "my car insurance"
    Then "Beitragsrechnung.pdf" is among the results

  Scenario: Without the expansion the English words miss the German document
    Given the generated PDF "Personal/Vertraege/Beitragsrechnung.pdf" says "Ihre Kfz-Versicherung. Jahresbeitrag 612,00 EUR."
    And the index is updated
    And Claude plans:
      """
      {"keywords": ["car", "insurance"], "synonyms": [], "senders": [], "doc_types": [],
       "date_from": "", "date_to": "", "folders": [], "intent": "find"}
      """
    When I ask "my car insurance"
    Then "Beitragsrechnung.pdf" is not among the results

  Scenario: The same question twice asks Claude's planner once
    Given Claude plans:
      """
      {"keywords": ["brake"], "synonyms": [], "senders": [], "doc_types": [], "date_from": "", "date_to": "", "folders": [], "intent": "find"}
      """
    When I ask "brake pads"
    And I ask "brake pads"
    Then Claude planned 1 time

  Scenario: Answers read only the five best pages
    Given 7 generated invoices for hosting
    And the index is updated
    And Claude plans:
      """
      {"keywords": ["hosting"], "synonyms": [], "senders": [], "doc_types": [], "date_from": "", "date_to": "", "folders": [], "intent": "answer"}
      """
    And Claude answers "Hosting cost EUR 10 [1]."
    When I ask "what did hosting cost"
    And I ask for the answer
    Then the answer read 5 pages

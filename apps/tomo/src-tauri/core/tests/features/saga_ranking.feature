Feature: Saga puts the newest of similar documents first, and what fits before what doesn't

  Background:
    Given today is "2026-12-26"

  Scenario: Of equally good documents the newest comes first
    Given a Saga folder with the generated PDFs:
      | file                        | pages                 |
      | Car/2019-04-01 Service.pdf  | Oil change and brakes |
      | Car/2025-04-01 Service.pdf  | Oil change and brakes |
      | Car/2022-04-01 Service.pdf  | Oil change and brakes |
    And the index is updated
    And Claude is not set up
    When I ask "brakes"
    Then the results are in the order "2025-04-01 Service.pdf, 2022-04-01 Service.pdf, 2019-04-01 Service.pdf"

  Scenario: The newest comes first among documents found by meaning too
    Given a Saga folder with the generated PDFs:
      | file                   | pages               |
      | Car/2019-04-01 Kfz.pdf | Ihre Kfz-Versicherung |
      | Car/2025-04-01 Kfz.pdf | Ihre Kfz-Versicherung |
    And the model is ready
    And the index is updated
    And Claude is not set up
    When I ask "vehicle coverage"
    Then the results are in the order "2025-04-01 Kfz.pdf, 2019-04-01 Kfz.pdf"

  Scenario: A new document that fits worse stays behind the old one that fits
    Given a Saga folder with the generated PDFs:
      | file                          | pages                                                       |
      | Firm/2012-05-01 Register.pdf  | Registry card of the company                                |
      | Shop/2026-12-01 Voucher.pdf   | A gift card for the shop around the corner, valid all year  |
    And the index is updated
    And Claude is not set up
    When I ask "registry card company"
    Then the first result is "2012-05-01 Register.pdf" at page 1

  Scenario: Claude picks from more documents than are shown
    Given a Saga folder with the generated PDFs:
      | file        | pages |
      | Empty.pdf   | Nothing here |
    And 15 generated invoices for hosting
    And the index is updated
    And Claude plans:
      """
      {"keywords": ["hosting"], "synonyms": [], "senders": [], "doc_types": [], "date_from": "", "date_to": "", "folders": [], "intent": "find"}
      """
    And Claude ranks the hits with the reason "A hosting invoice"
    When I ask "hosting"
    Then Claude ranked 15 hits
    And there are 10 results

  Scenario: What Claude may not see comes before what Claude found irrelevant
    Given a Saga folder with the generated PDFs:
      | file                | pages                     |
      | Open/Hosting A.pdf  | Hosting invoice for March |
      | Open/Hosting B.pdf  | Hosting                   |
      | Vault/Hosting C.pdf | A long contract about many things, among them the hosting of our site |
    And the index is updated
    And the folders "Vault" are excluded from Claude
    And Claude plans:
      """
      {"keywords": ["hosting"], "synonyms": [], "senders": [], "doc_types": [], "date_from": "", "date_to": "", "folders": [], "intent": "find"}
      """
    And Claude finds only "Hosting A.pdf" relevant
    When I ask "hosting"
    Then the results are in the order "Hosting A.pdf, Hosting C.pdf, Hosting B.pdf"

  Scenario: A document one of Claude's synonyms names is not buried by documents only close in meaning
    Given a Saga folder with the generated PDFs:
      | file                   | pages                        |
      | Firm/Registry card.pdf | Company data of the register |
    And 35 generated policies for a Kfz-Versicherung
    And the model is ready
    And the index is updated
    And Claude plans:
      """
      {"keywords": ["vehicle", "coverage"], "synonyms": ["registry card"], "senders": [], "doc_types": [], "date_from": "", "date_to": "", "folders": [], "intent": "find"}
      """
    And Claude ranks the hits with the reason "Fits"
    When I ask "vehicle coverage"
    Then the first result is "Registry card.pdf" at page 1

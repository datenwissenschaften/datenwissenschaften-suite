Feature: Saga's semantic index finds pages by meaning, across German and English
  A fake embedder stands in for the local model here: it maps a few words in both languages to shared
  meanings. The real model (multilingual-e5-small) was checked by hand on generated PDFs.

  Background:
    Given a Saga folder with the generated PDFs:
      | file                                             | pages                                                    |
      | Personal/Vertraege/Beitragsrechnung.pdf          | Ihre Kfz-Versicherung. Jahresbeitrag 612,00 EUR.         |
      | Business/Insurance/2025-03-14 Policy renewal.pdf | Professional indemnity renewal from Example Insurance.   |
      | Personal/Home/Electricity bill.pdf               | Electricity consumption for the month. Total EUR 88.00   |

  Scenario: An English question finds a German-only document by meaning alone
    Given the model is ready
    And the index is updated
    And Claude is not set up
    When I ask "vehicle coverage"
    Then the first result is "Beitragsrechnung.pdf" at page 1

  Scenario: Until the model is ready Saga searches with words only
    Given the index is updated
    And Claude is not set up
    When I ask "vehicle coverage"
    Then there are no results

  Scenario: Pages are embedded once, and again only when their file changes
    Given the model is ready
    And the index is updated
    When the index is updated
    Then 0 documents were embedded
    When "Personal/Home/Electricity bill.pdf" changes to "Gas bill for the winter"
    And the index is updated
    Then 1 documents were embedded

  Scenario: Long pages are split into overlapping chunks
    Then a page of 600 words gives 3 chunks

  Scenario: A document found by words and by meaning ranks above one found once
    Then fusing the word hits "A, B" with the semantic hits "B, C" gives "B, A, C"

  Scenario: The model is downloaded once and checked
    Given a model server with the file "model.onnx" saying "hello"
    When the model is fetched
    Then 1 model files were downloaded
    When the model is fetched
    Then 0 model files were downloaded

  Scenario: A model file with the wrong checksum is refused
    Given a model server with the file "model.onnx" saying "tampered"
    When the model is fetched
    Then fetching fails with "failed its checksum"
    And the model folder has no "model.onnx"

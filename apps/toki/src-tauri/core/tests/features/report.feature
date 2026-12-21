Feature: Performance report
  The report for one project and month lists the hours per task for the customer
  to approve. Its content is unchanged from the old Timesheets tool, and it is
  always in English.

  Background:
    Given the company "Example GmbH" at "Musterstraße 1; 12345 Musterstadt" submitted by "Erika Mustermann, Example GmbH"
    And a customer "Example Customer AG" with short name "ECAG" at "Hauptstraße 5; 54321 Beispielstadt"
    And a project "PRJ-2026-01" of "Example Customer AG" with purchase order "4500123456"
    And I entered "2" on "PRJ-2026-01" for "XYZ-2 Reports" on 2026-03-02
    And I entered "1:30" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-03
    And I entered "0:45" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-31
    And I entered "8" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-04-01

  Scenario: The report sums the month's hours per task
    When I make the report for "PRJ-2026-01" and 2026-03 on 2026-04-02
    Then the report title is "Performance Report March 2026"
    And the report says "Purchase Order 4500123456"
    And the report is dated "2026-04-02"
    And the report rows are:
      | task             | hours |
      | ABC-1 Login page | 2.25  |
      | XYZ-2 Reports    | 2.00  |
    And the report total is "4.25"
    And the report bills to "Example Customer AG; Hauptstraße 5; 54321 Beispielstadt"
    And the report is "Submitted by Erika Mustermann, Example GmbH" and "Approved by ECAG"
    And the report file name is "Performance_Report_PRJ-2026-01_March_2026.pdf"

  Scenario: Without a purchase order the line is left out
    Given a project "Internal" of "Example Customer AG"
    And I entered "1" on "Internal" for "Setup" on 2026-03-02
    When I make the report for "Internal" and 2026-03 on 2026-04-02
    Then the report has no purchase order

  Scenario: Without a "Submitted by" text the company name is used
    Given the company "Example GmbH" at "Musterstraße 1" submitted by ""
    When I make the report for "PRJ-2026-01" and 2026-03 on 2026-04-02
    Then the report is "Submitted by Example GmbH" and "Approved by ECAG"

  Scenario Outline: File names keep only letters and digits of the project
    Then the report file name for "<project>" and <month> is "<file>"

    Examples:
      | project      | month   | file                                               |
      | PRJ-2026-01  | 2026-03 | Performance_Report_PRJ-2026-01_March_2026.pdf      |
      | Web Shop/2.0 | 2026-12 | Performance_Report_Web-Shop-2-0_December_2026.pdf  |

  Scenario: A month without hours has no report
    When I make the report for "PRJ-2026-01" and 2026-05 on 2026-06-01
    Then the report is refused with a message that mentions "No hours"

  Scenario: Without a company name there is no report
    Given the company "" at "" submitted by ""
    When I make the report for "PRJ-2026-01" and 2026-03 on 2026-04-02
    Then the report is refused with a message that mentions "company name"

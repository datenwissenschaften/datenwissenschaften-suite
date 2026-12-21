Feature: Signing the built PDF
  The Sign button sends the current file's PDF to the owner's signing service and keeps the signed copy in a
  "signed" folder beside the build's output folder, so the next build never overwrites a signature.

  Scenario Outline: The signed copy goes into a "signed" folder beside the output folder
    Given the open project root is "Book"
    When "<pdf>" is to be signed
    Then the signed copy is "<signed>"

    Examples:
      | pdf                           | signed                        |
      | Book/_build/output/policy.pdf | Book/_build/signed/policy.pdf |
      | Book/output/letter.pdf        | Book/signed/letter.pdf        |
      | Book/letter.pdf               | Book/signed/letter.pdf        |

  Scenario: Only PDFs inside the open project are signed
    Given the open project root is "Book"
    When "Other/_build/output/policy.pdf" is to be signed
    Then signing is refused with "outside"
    When "Book/policy.md" is to be signed
    Then signing is refused with "PDF"

  Scenario: The PDF travels as the form field "file"
    When the request for "policy.pdf" is built with the boundary "b0undary"
    Then the request body is the form field "file" named "policy.pdf" holding the PDF, closed by "b0undary"

  Scenario Outline: A refusal shows the service's reason
    When the service answers <status> with '<body>'
    Then Sumi shows "<message>"

    Examples:
      | status | body                                                   | message                                                              |
      | 422    | {"detail":"The PDF has 2 signature fields; only one."} | Not signed: The PDF has 2 signature fields; only one.               |
      | 401    | {"detail":"Send the API token."}                        | Not signed: the signing service refused the token (Settings → Signing). |
      | 502    | Bad Gateway                                            | Not signed: the signing service answered 502.                       |

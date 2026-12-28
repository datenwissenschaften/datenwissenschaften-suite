Feature: Shizuka asks "How is it?" only now and then
  At most every 40 min, 6 per day, only while I am active, not gaming, not in the first
  10 min, after the tier was stable for 3 min, and rarely (every 3 h) once a context has
  3 answers.

  Background:
    Given a new model
    And Shizuka started at 0 s

  Scenario: It asks once the rules allow it
    Then it asks at 4000 s

  Scenario Outline: It stays silent <when>
    Given <situation>
    Then it does not ask at <time> s

    Examples:
      | when                                    | situation                                            | time  |
      | too soon after the last question        | it asked at 4000 s                                   | 4100  |
      | while I am away                         | I have been idle for 120 s                           | 9000  |
      | while gaming                            | a game runs full screen                              | 9000  |
      | in the first 10 minutes                 | Shizuka started at 0 s                               | 500   |
      | before the tier was stable for 3 minutes | the tier has been stable for 100 s                  | 4000  |
      | when I switched questions off           | questions are switched off                           | 4000  |
      | after 6 questions a day                 | it asked at 1000, 4000, 7000, 10000, 13000 and 16000 s | 19000 |

  Scenario: Rarely once the context is known
    Given it asked at 4000 s
    And I answered "right" 3 times
    Then it does not ask at 6401 s
    And it asks at 14800 s

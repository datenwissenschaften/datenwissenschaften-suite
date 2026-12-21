Feature: Shizuka asks "How is it?" only now and then
  At most every 40 min, 6 per day, only while I am active, not gaming, not in the first
  10 min, after the tier was stable for 3 min, and rarely (every 3 h) once a context has
  3 answers.

  Background:
    Given a new model
    And Shizuka started at 0 s

  Scenario: It asks once the rules allow it
    Then it asks at 4000 s

  Scenario: Not again too soon
    Given it asked at 4000 s
    Then it does not ask at 4100 s

  Scenario: Not while I am away
    Given I have been idle for 120 s
    Then it does not ask at 9000 s

  Scenario: Not while gaming
    Given a game runs full screen
    Then it does not ask at 9000 s

  Scenario: Not in the first 10 minutes
    Then it does not ask at 500 s

  Scenario: Not before the tier was stable for 3 minutes
    Given the tier has been stable for 100 s
    Then it does not ask at 4000 s

  Scenario: Not when I switched questions off
    Given questions are switched off
    Then it does not ask at 4000 s

  Scenario: At most 6 times a day
    Given it asked at 1000, 4000, 7000, 10000, 13000 and 16000 s
    Then it does not ask at 19000 s

  Scenario: Rarely once the context is known
    Given it asked at 4000 s
    And I answered "right" 3 times
    Then it does not ask at 6401 s
    And it asks at 14800 s

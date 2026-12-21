Feature: Shizuka learns how much noise is fine where
  Noise tolerance is the sum of learned biases for the audio situation, the focused app and
  the time of day. Feedback and manual overrides nudge them, never beyond +-1.5.

  Scenario: The priors make headphones more tolerant and nights less
    Given a new model
    Then the tolerance with "headphones" is higher than with "silent"
    And the tolerance at "night" is lower than at "day"

  Scenario: "Too loud" lowers the tolerance, and it saturates at the limit
    Given a new model
    When I answer "too_loud" while "code.exe" is focused
    Then the tolerance for "code.exe" is lower than before
    When I answer "more_power" 100 times while "code.exe" is focused
    Then every bias stays within 1.5

  Scenario: An override learns its direction
    Given a new model
    When Auto wanted "quiet" but I chose "performance" while "game.exe" is focused
    Then the app bias of "game.exe" is positive

  Scenario: The learned state survives a save and load
    Given a new model
    When I answer "too_loud" while "code.exe" is focused
    And the model is saved and loaded again
    Then the loaded biases equal the saved ones

  Scenario: A model.json written by the Python Shizuka loads as-is
    Given the model file:
      """
      {"bias": {"audio": {"silent": -0.12}, "app": {"vscodium.exe": 0.3}, "hour": {}},
       "counts": {"silent|vscodium.exe": 4}, "asks": [1765000000.5]}
      """
    Then the app bias of "vscodium.exe" is 0.3
    And the strongest learned biases are "app:vscodium.exe 0.3, audio:silent -0.12"

  Scenario: A broken model.json starts from the priors
    Given the model file:
      """
      {"bias": [
      """
    Then the model is new

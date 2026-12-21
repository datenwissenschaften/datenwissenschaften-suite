Feature: Shizuka's control loop
  Every 2 s Shizuka reads the sensors, decides a tier and applies it (Windows power mode and,
  through the admin bridge, the ASUS fan profile). Manual changes are learned and respected.

  Background:
    Given Shizuka in mode "auto" started at 0 s

  Scenario: Auto starts at Balanced and applies a tier only when it changes
    When a tick runs at 0 s
    Then it applies "balanced"
    When a tick runs at 2 s
    Then it applies nothing

  Scenario: Low load steps down to Quiet after 75 s
    When ticks run every 2 s from 0 s to 80 s
    Then the tier is "quiet"

  Scenario: A fixed mode applies that tier
    Given Shizuka in mode "performance" started at 0 s
    When a tick runs at 0 s
    Then it applies "performance"

  Scenario: Calls never run in Quiet
    When ticks run every 2 s from 0 s to 80 s
    And a tick runs at 82 s during a call
    Then it applies "balanced"

  Scenario: Fn+F during Auto is learned and held for 15 minutes
    When a tick runs at 0 s
    And a tick runs at 12 s while the bridge reports fan profile 1 after applying 0
    Then it applies "performance"
    And the feedback log has "manual"
    And the app bias of "code.exe" is positive
    When a tick runs at 600 s
    Then the tier is "performance"
    When ticks run every 2 s from 913 s to 1000 s
    Then the tier is "balanced"

  Scenario: The Windows power slider in a fixed mode changes the mode
    Given Shizuka in mode "quiet" started at 0 s
    When a tick runs at 0 s
    And a tick runs at 2 s while Windows is in "performance" mode
    Then it applies "performance"
    And the mode is "performance"
    And the settings were saved

  Scenario: Plugging in re-applies the tier instead of counting as a manual change
    When a tick runs at 0 s on battery
    And a tick runs at 2 s while Windows is in "performance" mode
    Then it applies "balanced"
    And the mode is "auto"
    And nothing was learned

  Scenario: "Too loud" in Auto goes one tier down at once
    When a tick runs at 0 s
    And I send "too_loud" at 1 s
    And a tick runs at 2 s
    Then it applies "quiet"
    And the feedback log has "too_loud"
    And the model was saved

  Scenario: Feedback in a fixed mode moves the mode one step
    Given Shizuka in mode "balanced" started at 0 s
    When a tick runs at 0 s
    And I send "more_power" at 1 s
    Then the mode is "performance"

  Scenario: A scroll wheel's burst of feedback counts once
    When a tick runs at 0 s
    And I send "too_loud" at 1 s
    And I send "too_loud" at 2 s
    Then the feedback log has 1 entry

  Scenario: Choosing a fixed mode while in Auto is learned as an override
    When a tick runs at 0 s
    And I choose mode "performance" at 1 s
    Then the mode is "performance"
    And the feedback log has "override"
    And the app bias of "code.exe" is positive

  Scenario: Cycling goes Auto, Quiet, Balanced, Performance and back
    When I cycle the mode 4 times
    Then the modes were "quiet, balanced, performance, auto"

  Scenario: Saying what the output is is remembered
    When a tick runs at 0 s
    And I say the output is "headphones" at 1 s
    And a tick runs at 2 s
    Then the audio situation in the status is "headphones"
    And the settings remember "Speakers (Sound Blaster G3)" as "headphones"

  Scenario: It asks after a long stable while, once
    When a tick runs at 4000 s
    Then it asks how "balanced" is with "code.exe"
    When a tick runs at 4002 s
    Then it does not ask

  Scenario: The status keeps the Python Shizuka's fields
    When a tick runs at 0 s
    Then the status has "mode, tier, held, load, load_avg, audio, device, app, headphones, playing, output_guessed, call, fullscreen, ac, fan, gpu_fan, temp, bridge, bias, learned, ask, score"

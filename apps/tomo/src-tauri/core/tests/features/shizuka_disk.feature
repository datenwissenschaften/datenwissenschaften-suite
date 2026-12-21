Feature: The disk alarm warns before C: fills up
  It never deletes anything. It warns below 30 GB free, or when 20 GB vanish within 5 min,
  and repeats a warning at most every 30 min.

  Scenario: Quiet while plenty is free
    When 500 GB are free at 0 s
    And 498 GB are free at 60 s
    Then there is no disk warning

  Scenario: A fast drop warns once
    When 500 GB are free at 0 s
    And 475 GB are free at 60 s
    Then the disk warning says "lost 25 GB"
    When 450 GB are free at 120 s
    Then there is no disk warning

  Scenario: A slow drop does not warn
    When free space shrinks by 1 GB per minute from 500 GB for 30 minutes
    Then there was never a disk warning

  Scenario: Low free space warns
    When 25 GB are free at 0 s
    Then the disk warning says "Only 25 GB"

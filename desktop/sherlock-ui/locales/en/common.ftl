# Shared texts of every program: dates, sizes, counts (lot I-01). Plain, warm and direct
# English, sentence case.

common-month-short = { $month ->
    [1] Jan
    [2] Feb
    [3] Mar
    [4] Apr
    [5] May
    [6] Jun
    [7] Jul
    [8] Aug
    [9] Sep
    [10] Oct
    [11] Nov
   *[12] Dec
}
common-today-at = today, { $time }
common-yesterday-at = yesterday, { $time }
common-date-this-year = { $day } { $month }
common-date-other-year = { $day } { $month } { $year }
common-date-full = { $day } { $month } { $year }, { $time }
common-size-bytes = { $count ->
    [one] { $count } byte
   *[other] { $count } bytes
}
common-size-kilo = { $size } kB
common-size-mega = { $size } MB
common-size-giga = { $size } GB
common-items = { $count ->
    [0] empty
    [one] 1 item
   *[other] { $count } items
}
common-clock-am = { $time } AM
common-clock-pm = { $time } PM
common-percent = { $value }%

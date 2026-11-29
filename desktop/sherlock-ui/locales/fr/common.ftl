# Shared texts of every program: dates, sizes, counts (lot I-01). French is the reference
# language: the user is addressed as « tu ».

common-month-short = { $month ->
    [1] janv.
    [2] févr.
    [3] mars
    [4] avr.
    [5] mai
    [6] juin
    [7] juil.
    [8] août
    [9] sept.
    [10] oct.
    [11] nov.
   *[12] déc.
}
common-today-at = aujourd'hui, { $time }
common-yesterday-at = hier, { $time }
common-date-this-year = { $day } { $month }
common-date-other-year = { $day } { $month } { $year }
common-date-full = { $day } { $month } { $year }, { $time }
common-size-bytes = { $count ->
    [one] { $count } octet
   *[other] { $count } octets
}
common-size-kilo = { $size } Ko
common-size-mega = { $size } Mo
common-size-giga = { $size } Go
common-items = { $count ->
    [0] vide
    [one] 1 élément
   *[other] { $count } éléments
}
common-clock-am = { $time } AM
common-clock-pm = { $time } PM
common-percent = { $value } %

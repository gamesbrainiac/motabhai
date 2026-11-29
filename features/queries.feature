Feature: Queries
  Templates list records with queries: start from a record's children, then
  filter, order and slice. The fixture blog has four posts:

  - first-post, 2026-11-29, tagged rust and cms;
  - second-post, 2026-12-06, category life, featured;
  - draft, 2026-12-24, hidden;
  - unlisted, 2027-01-01, not discoverable.

  Background:
    Given the fixture site "site"
    And the site has been loaded

  Rule: Children are ordered by the parent model, and some are left out

    Scenario: The blog model orders posts newest first
      When I query the children of "/blog"
      Then the query returns, in order:
        | /blog/second-post |
        | /blog/first-post  |

    Scenario: Hidden records can be included
      When I query the children of "/blog"
      And I include hidden records
      Then the query returns, in order:
        | /blog/draft       |
        | /blog/second-post |
        | /blog/first-post  |

    Scenario: Undiscoverable records can be included
      When I query the children of "/blog"
      And I include undiscoverable records
      Then the query returns, in order:
        | /blog/unlisted    |
        | /blog/second-post |
        | /blog/first-post  |

    Scenario: Both can be included
      When I query the children of "/blog"
      And I include hidden records
      And I include undiscoverable records
      Then the query counts 4 records

    Scenario: Without a model order, children come in _id order
      When I query the children of "/"
      Then the query returns, in order:
        | /about |
        | /blog  |

    Scenario: A record with no children, or no record, gives nothing
      When I query the children of "/blog/first-post"
      Then the query returns nothing
      When I query the children of "/nope"
      Then the query returns nothing

  Rule: The order can be replaced

    Scenario Outline: Ordering by <keys>
      When I query the children of "/blog"
      And I include undiscoverable records
      And I order by "<keys>"
      Then the query returns, in order:
        | <first>  |
        | <second> |
        | <third>  |

      Examples:
        | keys            | first             | second            | third             |
        | title           | /blog/first-post  | /blog/second-post | /blog/unlisted    |
        | -title          | /blog/unlisted    | /blog/second-post | /blog/first-post  |
        | pub_date        | /blog/first-post  | /blog/second-post | /blog/unlisted    |
        | _id             | /blog/first-post  | /blog/second-post | /blog/unlisted    |
        | -category, _id  | /blog/first-post  | /blog/unlisted    | /blog/second-post |

    Scenario: Records missing the sort field come first
      When I query the children of "/blog"
      And I order by "summary, _id"
      Then the query returns, in order:
        | /blog/first-post  |
        | /blog/second-post |

  Rule: Filters keep the records that match

    Scenario Outline: Keeping records where <field> <op> <value>
      When I query the children of "/blog"
      And I keep records where <field> <op> <value>
      Then the query returns, in order:
        | <result> |

      Examples:
        | field    | op       | value        | result            |
        | title    | ==       | "First post" | /blog/first-post  |
        | category | !=       | "life"       | /blog/first-post  |
        | pub_date | <        | 2026-12-01   | /blog/first-post  |
        | pub_date | <=       | 2026-11-29   | /blog/first-post  |
        | pub_date | >        | 2026-12-01   | /blog/second-post |
        | pub_date | >=       | 2026-12-06   | /blog/second-post |
        | tags     | contains | "cms"        | /blog/first-post  |
        | title    | contains | "Sec"        | /blog/second-post |
        | _id      | ==       | "first-post" | /blog/first-post  |

    Scenario Outline: Dates compare with dates written as text
      Templates pass dates as ISO 8601 text, which compares with date and
      date-time fields as the date it names.

      When I query the children of "/blog"
      And I keep records where pub_date <op> "<value>"
      Then the query returns, in order:
        | <result> |

      Examples:
        | op | value               | result            |
        | <  | 2026-12-01          | /blog/first-post  |
        | == | 2026-12-06          | /blog/second-post |
        | >  | 2026-11-29T12:00:00 | /blog/second-post |

    Scenario: Text that is not a date never matches a date field
      When I query the children of "/blog"
      And I keep records where pub_date < "soon"
      Then the query returns nothing

    Scenario: Keeping records where a field is set
      When I query the children of "/blog"
      And I keep records where featured is set
      Then the query returns, in order:
        | /blog/second-post |

    Scenario: Filters can be negated
      When I query the children of "/blog"
      And I drop records where _id == "first-post"
      Then the query returns, in order:
        | /blog/second-post |

    Scenario: Filters can be combined with "or"
      When I query the children of "/blog"
      And I keep records matching any of:
        | category | == | "life"       |
        | title    | == | "First post" |
      Then the query returns, in order:
        | /blog/second-post |
        | /blog/first-post  |

    Scenario: Several filters must all match
      When I query the children of "/blog"
      And I keep records where tags contains "rust"
      And I keep records where pub_date > 2026-12-01
      Then the query returns nothing

    Scenario: A missing field never equals anything, but always differs
      When I query the children of "/blog"
      And I keep records where nope == 1
      Then the query counts 0 records
      When I query the children of "/blog"
      And I keep records where nope != 1
      Then the query counts 2 records

  Rule: Results can be sliced

    Scenario: Limit and count
      When I query the children of "/blog"
      And I limit it to 1
      Then the query counts 1 record
      And the first result is "/blog/second-post"

    Scenario: Offset skips records
      When I query the children of "/blog"
      And I skip 1
      Then the first result is "/blog/first-post"

    Scenario: Skipping past the end leaves nothing
      When I query the children of "/blog"
      And I skip 5
      Then there is no first result

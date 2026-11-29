Feature: Images
  An attachment that is a PNG, JPEG, GIF or WebP image tells templates its
  `width`, `height`, `format` and `exif` data, and makes thumbnails with
  `thumbnail(width, height, mode)`. Thumbnails are built beside the image,
  only the ones some page asks for, and are rebuilt only when the image
  changes.

  Background:
    Given a new site
    And the file "models/page.toml":
      """
      [fields.title]
      type = "string"
      """
    And the file "templates/page.html":
      """
      {{ this.title }}
      """
    And the empty file "content/index.md"
    And the image "content/photo.png" of 40x30

  Rule: Image attachments describe themselves

    Scenario Outline: A <format> image
      Given the image "content/<file>" of 40x30
      When the record "/" is rendered with:
        """
        {% set image = site.get("/").attachments|selectattr("id", "eq", "<file>")|first %}{{ image.width }}x{{ image.height }} {{ image.format }}
        """
      Then the result is "40x30 <format>"

      Examples:
        | file      | format |
        | photo.png | png    |
        | photo.jpg | jpeg   |
        | photo.gif | gif    |
        | photo.webp | webp  |

    Scenario: The format comes from the content, not the extension
      Given the image "content/photo.png" of 40x30
      And the file "content/notes.png":
        """
        not an image
        """
      When the record "/" is rendered with:
        """
        {% for a in this.attachments %}{{ a.id }}: {{ a.format }} {{ a.width }}; {% endfor %}
        """
      Then the result is "notes.png:  ; photo.png: png 40;"

  Rule: EXIF data is read

    Scenario: EXIF fields
      Given the image "content/photo.jpg" of 40x30 with EXIF:
        | tag              | value               |
        | Make             | Fujifilm            |
        | Model            | X100V               |
        | LensModel        | 23mm F2             |
        | Artist           | Jo                  |
        | DateTimeOriginal | 2026:11:29 10:30:00 |
        | ISO              | 400                 |
        | FNumber          | 2.8                 |
        | FocalLength      | 23                  |
        | ExposureTime     | 1/250               |
        | GPSLatitude      | 51.5                |
        | GPSLongitude     | -0.125              |
      When the record "/" is rendered with:
        """
        {% set exif = (this.attachments|selectattr("id", "eq", "photo.jpg")|first).exif -%}
        {{ exif.camera_make }} {{ exif.camera_model }}, {{ exif.lens_model }}, by {{ exif.artist }}
        {{ exif.created_at|dateformat("%Y-%m-%d %H:%M") }}
        ISO {{ exif.iso }}, f/{{ exif.f_num }}, {{ exif.focal_length }} mm, {{ exif.exposure_time }} s
        {{ exif.latitude }}, {{ exif.longitude }}
        """
      Then the result is:
        """
        Fujifilm X100V, 23mm F2, by Jo
        2026-11-29 10:30
        ISO 400, f/2.8, 23.0 mm, 1/250 s
        51.5, -0.125
        """

    Scenario: An image without EXIF has every field empty
      When the record "/" is rendered with:
        """
        [{{ this.attachments[0].exif.camera_make }}][{{ this.attachments[0].exif.created_at }}]
        """
      Then the result is "[][]"

    Scenario: The size is as the image is displayed, after its EXIF orientation
      Given the image "content/photo.jpg" of 40x30 with EXIF:
        | tag         | value |
        | Orientation | 6     |
      When the record "/" is rendered with:
        """
        {% set image = this.attachments|selectattr("id", "eq", "photo.jpg")|first %}{{ image.width }}x{{ image.height }} {{ image.exif.orientation }}
        """
      Then the result is "30x40 6"

  Rule: Thumbnails fit, crop or stretch the image

    Scenario Outline: thumbnail(<arguments>) of a 40x30 image
      When the record "/" is rendered with:
        """
        {% set t = this.attachments[0].thumbnail(<arguments>) %}{{ t }} {{ t.width }}x{{ t.height }}
        """
      Then the result is "<url> <size>"

      Examples:
        | arguments              | url                  | size  |
        | 20                     | /photo@20x15.png     | 20x15 |
        | none, 15               | /photo@20x15.png     | 20x15 |
        | 20, 10                 | /photo@13x10.png     | 13x10 |
        | width=20               | /photo@20x15.png     | 20x15 |
        | height=6, width=100    | /photo@8x6.png       | 8x6   |
        | 100                    | /photo@40x30.png     | 40x30 |
        | 20, 20, "crop"         | /photo@20x20_crop.png | 20x20 |
        | 8, 6, "crop"           | /photo@8x6.png       | 8x6   |
        | 20, 20, "stretch"      | /photo@20x20.png     | 20x20 |
        | 80, 60, mode="stretch" | /photo@80x60.png     | 80x60 |

    Scenario: Thumbnail links are under the base path
      Given the file "motabhai.toml":
        """
        [project]
        name = "Images"
        url = "https://user.github.io/repo/"
        """
      When the record "/" is rendered with:
        """
        {{ this.attachments[0].thumbnail(20) }} {{ this.attachments[0].thumbnail(20)|url }} {{ this.attachments[0].thumbnail(20).url_path }}
        """
      Then the result is "/repo/photo@20x15.png /repo/photo@20x15.png /photo@20x15.png"

    Scenario Outline: thumbnail(<arguments>) is an error
      When the record "/" is rendered with:
        """
        {{ this.attachments[0].thumbnail(<arguments>) }}
        """
      Then rendering fails with the error "motabhai::template::invalid_thumbnail" at "templates/scenario.html:1:23"

      Examples:
        | arguments        |
        |                  |
        | 0                |
        | -5               |
        | 2.5              |
        | "20"             |
        | 20, mode="zoom"  |
        | 20, none, "crop" |
        | 20, 20, "fit", 1 |
        | 20, width=30     |
        | 20, size=30      |

    Scenario: A file that is not an image has no thumbnails
      Given the file "content/notes.txt":
        """
        text
        """
      When the record "/" is rendered with:
        """
        {{ (this.attachments|selectattr("id", "eq", "notes.txt")|first).thumbnail(20) }}
        """
      Then rendering fails with the error "motabhai::template::invalid_thumbnail" at "templates/scenario.html:1:64"

  Rule: The thumbnails pages ask for are built, and rebuilt only when they change

    Background:
      Given the file "templates/page.html":
        """
        <img src="{{ this.attachments[0].thumbnail(20) }}" srcset="{{ this.attachments[0].thumbnail(10) }} 10w, {{ this.attachments[0].thumbnail(20) }} 20w">
        <img src="{{ this.attachments[0].thumbnail(none, 15) }}">
        """

    Scenario: Each thumbnail is built once, at its size
      When the site is built
      Then building succeeds
      And the built files are:
        | index.html       |
        | photo.png        |
        | photo@10x8.png   |
        | photo@20x15.png  |
      And the built image "photo@20x15.png" is 20x15
      And the built image "photo@10x8.png" is 10x8
      And the built image "photo@20x15.png" is upright
      And the inputs of "index.html" are:
        | config                        |
        | record /                      |
        | template page.html            |
        | thumbnail fit -x15 /photo.png |
        | thumbnail fit 10x- /photo.png |
        | thumbnail fit 20x- /photo.png |
      And the inputs of "photo@20x15.png" are:
        | attachment /photo.png |

    Scenario: A cropped thumbnail fills its size
      Given the file "templates/page.html":
        """
        {{ this.attachments[0].thumbnail(10, 20, "crop") }}
        """
      When the site is built
      Then the built image "photo@10x20_crop.png" is 10x20

    Scenario: A JPEG turned by its EXIF orientation gets upright thumbnails
      Given the image "content/photo.jpg" of 40x30 with EXIF:
        | tag         | value |
        | Orientation | 6     |
      And the file "templates/page.html":
        """
        {{ (this.attachments|selectattr("id", "eq", "photo.jpg")|first).thumbnail(15) }}
        """
      When the site is built
      Then the built image "photo@15x20.jpg" is 15x20
      And the built image "photo@15x20.jpg" is upright

    Scenario: A thumbnail of a hidden record's image is still built
      Given the file "content/drafts/index.md":
        """
        +++
        _hidden = true
        +++
        """
      And the image "content/drafts/sketch.png" of 40x30
      And the file "templates/page.html":
        """
        {{ site.get("/drafts").attachments[0].thumbnail(20) }}
        """
      When the site is built
      Then the built image "drafts/sketch@20x15.png" is 20x15
      And there is no built file "drafts/sketch.png"

    Scenario: A thumbnail with the name of an existing file is an error
      Given the image "content/photo@20x15.png" of 1x1
      When the site is built
      Then building fails with the error "motabhai::build::output_conflict" at "photo@20x15.png"

    Scenario: Building again makes no thumbnails
      When the site is built
      And the site is built again
      Then nothing was rebuilt

    Scenario: Changing the image rebuilds its thumbnails but not the page
      When the site is built
      And the image "content/photo.png" is now 80x60
      And the site is built again
      Then these outputs were rebuilt:
        | photo.png       |
        | photo@10x8.png  |
        | photo@20x15.png |
      And the output is the same as a clean build

    Scenario: Changing the image's shape rebuilds the pages too
      When the site is built
      And the image "content/photo.png" is now 30x30
      And the site is built again
      Then these outputs were rebuilt:
        | index.html      |
        | photo.png       |
        | photo@10x10.png |
        | photo@20x20.png |
        | photo@15x15.png |
      And these files were removed from the output:
        | photo@10x8.png  |
        | photo@20x15.png |
      And the output is the same as a clean build

    Scenario: A thumbnail no page asks for any more is removed
      When the site is built
      And the file "templates/page.html" now contains:
        """
        {{ this.attachments[0].thumbnail(20) }}
        """
      And the site is built again
      Then these outputs were rebuilt:
        | index.html |
      And these files were removed from the output:
        | photo@10x8.png |
      And the output is the same as a clean build

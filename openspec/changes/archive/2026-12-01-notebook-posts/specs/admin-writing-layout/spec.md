# Spec Delta

## MODIFIED Requirements

### Requirement: Which records get the writing layout
The edit page SHALL use the writing layout when the record's model has a field named `title` of type `string` and a `markdown` field marked `body = true`. Every other record SHALL keep the form layout unchanged. The choice SHALL apply to translations as to the primary language, and to notebook records as to Markdown records. The "New page" form SHALL keep the form layout.

#### Scenario: A post is edited as a document
- **GIVEN** a model with a string `title` and a Markdown `body = true` field
- **WHEN** the edit page of one of its records is requested
- **THEN** the page is marked as the writing layout

#### Scenario: A model without a body keeps the form
- **GIVEN** a model with a `title` but no body field
- **WHEN** the edit page of one of its records is requested
- **THEN** the page is the form layout as before

#### Scenario: A model whose title is not a string keeps the form
- **GIVEN** a model whose `title` field is of type `markdown`
- **WHEN** the edit page of one of its records is requested
- **THEN** the page is the form layout as before

#### Scenario: A notebook post is edited as a document
- **GIVEN** a model with a string `title`, a Markdown `body = true` field and `formats` allowing notebooks
- **WHEN** the edit page of one of its notebook records is requested
- **THEN** the page is marked as the writing layout

#### Scenario: The New page form keeps the form layout
- **WHEN** the "New page" form is requested for a model that gets the writing layout
- **THEN** the form is not marked as the writing layout

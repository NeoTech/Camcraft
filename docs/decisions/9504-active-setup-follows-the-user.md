## #9504 - The active setup is the one that the user looks at

**Decided.** A click on a setup, on its radio, on a row under it or on one of its
operations makes that setup active as view state: no undo step, and the project is
not changed. It is one rule in one place: the page that opens names its setup
(`State::show_subject`), so each door has it. Around it:

- The page of an operation does not stay open over the stock of another setup. The
  radio opens the page of the setup that it activates.
- Undo and Redo keep the setup of the page that is open. A step that only made a
  setup active (an agent's) is taken back as before.
- An agent keeps the setup that it made active, while the user looks at another one.
  The window shows a setup that an agent makes active. `get_selection` names both.
- A paste goes to the setup of the marked row, from each door.
- Each operation plays with the rates of the machine of its own setup, so the clock
  of the simulation does not depend on the active setup.
- What was read from the project itself (a refusal of the post, a post that runs)
  does not get old by a look (`State::document_version`).

**Why.** A click on an operation of another setup showed its heights and its path over
the stock and the work zero of the wrong setup.

**Dropped.** To refuse an agent's call when the user had looked elsewhere: a user who
looks around would stop the agent again and again. To keep the active setup out of the
project file: an older build reads it.

**Cost to change later.** Small: `state_active_setup.rs`.

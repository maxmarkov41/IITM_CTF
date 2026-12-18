# Every Clue Counts — OSINT Investigation Notes

**Category:** OSINT  
**Status:** Unsolved — no accepted flag has been confirmed.

## Challenge

The surviving receipt fragment contains:

```text
Expect More. Pay Less
Rec#: 0-1375-0044-9281
Items: Winter Gloves, Lip Balm, Deep Moisturizer
```

The challenge asks for the official name of the mall where the transaction took place, in the format `Shaastra{NAME_OF_THE_MALL}`.

## Investigation

1. The slogan `Expect More. Pay Less.` points strongly to Target.
2. Interpreting `1375` as a Target store number leads to Target store 1375, listed by Target as **Mpls Nicollet Mall**, at **900 Nicollet Mall, Minneapolis, Minnesota**.
3. Target's official store page confirms the store name and address: <https://www.target.com/sl/minneapolis/1375>.
4. An architectural project record describes **900 Nicollet Mixed Use** as an 800,000-square-foot mixed-use development containing a two-level Target store, other retail, offices, and underground parking: <https://www.archfieldoffice.com/architecture/900-nicollet-mixed-use/>.
5. The November 8, 1999 lease between Ryan 900, LLC and Retek Inc. describes the project block as bounded by Nicollet Mall, LaSalle Avenue, South 9th Street, and South 10th Street. It defines the leased **office building** as being above a two-storey Target store and says the office building was to be named `Retek Plaza` or `Retek Tower`. The lease separately labels the retail component `Target Retail Space`; it does not establish that either office-tower name is the mall's official name. Source: <https://bizcontracts.clubjuris.com/retek/retek-plaza.lease.1999.11.08.php>.
6. A 2017 local business-news report describes the Target store at 900 Nicollet Mall as also known as `Retek on the Mall`: <https://finance-commerce.com/2017/02/target-to-put-10m-into-downtown-store/>. This historical reference was investigated but did not yield an accepted flag.

## Candidates tested

The following candidates were submitted and reported incorrect by the participant:

- `Shaastra{NICOLLET_MALL}`
- `Shaastra{44TH_STREET_SHOPPING_CENTER}`
- `Shaastra{900_NICOLLET_MIXED_USE}`
- `Shaastra{RETEK_ON_THE_MALL}`

`Shaastra{900_NICOLLET_MALL}` was discussed as a possible candidate, but acceptance has **not** been confirmed in the conversation.

## Conclusion

The Target identification and the association of store 1375 with 900 Nicollet Mall are supported by Target's official store listing. However, that evidence does not establish the official mall name required by the challenge. The development and lease documents identify a mixed-use project and an office-building name, not an unambiguous shopping-mall name.

**Final flag: unresolved.** No flag should be presented as solved or submitted on the basis of these notes alone. The exact mall name still requires independent verification.

## #2493 - A move without axis words keeps the modal pose

A move without axis words keeps the stream's last tool pose across a section boundary.
The Tormach post stores that pose separately from the A position of the machine.
A stop, a jog or a tool change can leave the machine at a different angle.
The next section therefore still lifts to the machine's safe Z and states its index before its first traverse.

After a nonzero A, the post needs an explicit first angle or a section declaration of fixed vertical milling
(`PARAM SectionMode 3-axis`). The declaration establishes the upright return for the section.
An empty section never establishes a pose. An indexed or simultaneous mode alone gives no angle.
If the first motion is ambiguous, the post names the operation and refuses its motion.
An incremental probe retreat or a work-offset calculation after that refusal would use a trip that never occurred.
The post withholds both.
At program start and after an upright operation, the established prismatic entry still states A0 on an A machine.
This includes a zero-angle indexed operation whose recorded moves are all vertical.

The `fourth_axis_pose` test records a generated slot on the underside of a bar.
Every move in the serialized and parsed stream states the canonical A0 B180 C0 pose, which the microARC post resolves to A180.
The `script_rotary` tests pin the missing-angle refusal for an arc, a canned cycle and a probe move at A90.
They also cover the declared upright return with the same tool and with a tool change.

Treating silence as A0 would turn a raw A90 stream back to zero. Carrying A90 directly into
the next section would assume that its path and clearances were verified for that index.
Accepting that case later would require evidence of the new section's frame and clearance
and pins for the safe re-index. This decision changes only the Tormach milling post.
